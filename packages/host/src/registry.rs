use crate::rate_limit::RateLimiter;
use crate::snapshot::{self, ExtensionSnapshot, SourceSnapshot};
use crate::{CompiledExtension, ExtensionMetadata, HostError, HostResult, LoadedExtension};
use nomanga_core::extension::config::Setting;
use nomanga_core::extension::error::SourceError;
use nomanga_core::extension::filter::Filter;
use nomanga_core::extension::info::ExtensionInfo;
use nomanga_core::extension::rate_limit::SourceMethod;
use nomanga_core::extension::source::SourceInfo;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long to hold a source back when it says 429 without a `Retry-After`.
/// Long enough that a sweep stops walking into the same wall, short enough that
/// one unlucky call does not stall the rest of a session.
const BLIND_BACKOFF: Duration = Duration::from_secs(30);

/// The longest a `Retry-After` is taken at its word. The value comes from the
/// remote end and is slept off on a real thread, so an absurd one must not be
/// able to park a source for hours.
const MAX_BACKOFF: Duration = Duration::from_secs(300);

// Zero says no more than a missing header does: the site just refused a call, so
// "retry immediately" is not advice worth taking.
fn backoff_for(retry_after_secs: Option<u32>) -> Duration {
    match retry_after_secs {
        None | Some(0) => BLIND_BACKOFF,
        Some(secs) => Duration::from_secs(u64::from(secs)).min(MAX_BACKOFF),
    }
}

/// An extension names itself, and that name becomes a file name in the
/// extensions directory -- so it is held to characters that cannot form a path,
/// and to names that are ordinary visible files on every platform.
pub fn validate_extension_id(id: &str) -> HostResult<()> {
    let valid = !id.is_empty()
        && !id.starts_with('.')
        && !id.contains("..")
        && !is_reserved_device_name(id)
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));

    if valid {
        Ok(())
    } else {
        Err(HostError::InvalidExtensionId(id.to_owned()))
    }
}

// Windows resolves these to devices whatever extension follows, so `nul.wasm`
// would swallow the install.
fn is_reserved_device_name(id: &str) -> bool {
    let stem = id.split('.').next().unwrap_or(id).to_ascii_uppercase();

    match stem.as_bytes() {
        b"CON" | b"PRN" | b"AUX" | b"NUL" => true,
        [b'C', b'O', b'M', digit] | [b'L', b'P', b'T', digit] => matches!(digit, b'1'..=b'9'),
        _ => false,
    }
}

/// A path that is deleted on drop. Once it has been renamed into place there is
/// nothing left at it to delete.
struct TempFile(PathBuf);

impl TempFile {
    // Synced because a rename can reach the disk before the data it points at,
    // and a crash in between would leave an empty file under the final name.
    fn write(&self, bytes: &[u8]) -> std::io::Result<()> {
        let mut file = std::fs::File::create(&self.0)?;
        file.write_all(bytes)?;
        file.sync_all()
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        std::fs::remove_file(&self.0).ok();
    }
}

#[derive(Clone)]
pub struct SourceHandle {
    pub info: SourceInfo,
    pub extension_id: String,
    meta: Arc<ExtensionMetadata>,
    config: Arc<Mutex<HashMap<String, String>>>,
    transport: crate::transport::TransportShared,
    enabled: Arc<AtomicBool>,
    plugin: Arc<Mutex<Option<Loaded>>>,
    limiter: Arc<Mutex<RateLimiter>>,
    limits_fresh: Arc<AtomicBool>,
}

// The instant lives with the compiled artefact rather than beside it so the two
// can never disagree about whether a source is in use.
struct Loaded {
    compiled: CompiledExtension,
    last_used: Instant,
}

impl SourceHandle {
    // Compiling a source's wasm costs several MB of resident memory, so it
    // happens here -- on the first call that actually needs to run guest code --
    // rather than for every installed source at startup. The lock is held across
    // the build so a burst of concurrent first calls compiles once, not once
    // each.
    //
    // What is cached between calls is only the compiled code. The instance `f`
    // runs against is built here and dropped before this returns, which is what
    // hands back the linear memory the call grew: a source that parsed one
    // enormous page does not sit on that peak until the eviction sweep notices
    // it. Instantiating costs single-digit milliseconds against calls that are
    // dominated by the network.
    pub fn with_plugin<T>(
        &self,
        f: impl FnOnce(&mut LoadedExtension) -> HostResult<T>,
    ) -> HostResult<T> {
        // Checked before the lock so a source the user turned off can never
        // reach the build below, which is what bounds how much an install can
        // ever cost: only sources they opted into are compilable.
        self.ensure_enabled()?;

        let mut guard = self.plugin.lock().map_err(|_| HostError::Poisoned)?;

        // And again after it: the source may have been turned off while this
        // call queued, and building now would undo the release that came with it.
        self.ensure_enabled()?;

        if guard.is_none() {
            *guard = Some(Loaded {
                compiled: self.build()?,
                last_used: Instant::now(),
            });
        }

        let loaded = guard.as_mut().expect("just built");

        let mut instance = loaded.compiled.instantiate()?;

        self.refresh_limits(&mut instance);

        let result = f(&mut instance);

        // Before the timestamp, so the memory is already back by the time this
        // source can be considered idle.
        drop(instance);

        // Stamped on the way out, and for failures too: a call that errored
        // still means the user is on this source, and evicting it would only
        // make the retry slower.
        loaded.last_used = Instant::now();

        result
    }

    // A source may scale its budget by its own settings -- an API key that lifts
    // the ceiling -- and the snapshot is taken with no config at all, so what it
    // recorded is the anonymous floor. This is the first moment a configured
    // instance exists, so the real budget is read here and then left alone until
    // `set_config` says the settings moved.
    //
    // Failure keeps the floor rather than propagating: a source whose
    // `get_rate_limits` errors still works, and throttling it conservatively is
    // the safe outcome. The flag stays down so the next call retries.
    fn refresh_limits(&self, plugin: &mut LoadedExtension) {
        if self.limits_fresh.load(Ordering::Relaxed) {
            return;
        }

        let Ok(limits) = plugin.rate_limits(&self.info.id) else {
            return;
        };

        if let Ok(mut limiter) = self.limiter.lock() {
            limiter.replace(&limits);
            self.limits_fresh.store(true, Ordering::Relaxed);
        }
    }

    // `try_lock` because a source mid-call is in use by definition, and the
    // sweeper must never park behind a network round trip.
    fn evict_if_idle(&self, idle_for: Duration) -> bool {
        let Ok(mut guard) = self.plugin.try_lock() else {
            return false;
        };

        let idle = guard
            .as_ref()
            .is_some_and(|l| l.last_used.elapsed() >= idle_for);

        if idle {
            *guard = None;
        }

        idle
    }

    fn build(&self) -> HostResult<CompiledExtension> {
        let config = {
            let config = self.config.lock().map_err(|_| HostError::Poisoned)?;
            config.clone()
        };
        let hosts = self.info.hosts.clone();

        self.meta
            .compile(hosts.clone(), config, self.transport.context(hosts))
    }

    pub fn throttled<T>(
        &self,
        method: SourceMethod,
        f: impl FnOnce(&mut LoadedExtension) -> HostResult<T>,
    ) -> HostResult<T> {
        // Before reserving, so a source that is off neither sleeps nor spends
        // budget on a call that is going to be refused.
        self.ensure_enabled()?;

        let wait = {
            let mut limiter = self.limiter.lock().map_err(|_| HostError::Poisoned)?;
            limiter.reserve(method)
        };
        if !wait.is_zero() {
            std::thread::sleep(wait);
        }

        let result = self.with_plugin(f);

        // A 429 is the site stating its own budget, and it is the only budget
        // anyone here can be sure of. The SDK already parses `Retry-After` into
        // the error; without this it travelled to the caller as a plain failure
        // and the next call went out just as fast as the one that earned it.
        if let Err(HostError::Source(SourceError::RateLimited {
            retry_after_secs, ..
        })) = &result
            && let Ok(mut limiter) = self.limiter.lock()
        {
            limiter.penalise(backoff_for(*retry_after_secs));
        }

        result
    }

    // Settings reach the guest through the manifest, which is fixed once a
    // plugin is built, so the instance is dropped rather than rebuilt here --
    // the next call picks the new values up.
    pub fn set_config(&self, config: HashMap<String, String>) -> HostResult<()> {
        {
            let mut current = self.config.lock().map_err(|_| HostError::Poisoned)?;
            *current = config;
        }

        let mut plugin = self.plugin.lock().map_err(|_| HostError::Poisoned)?;

        // The budget may have been keyed to whatever just changed, so it is
        // re-read on the next call rather than carried over. Cleared under the
        // lock because a call still running on the old settings would otherwise
        // mark its own answer fresh afterwards.
        self.limits_fresh.store(false, Ordering::Relaxed);
        *plugin = None;

        Ok(())
    }

    pub fn is_loaded(&self) -> bool {
        self.plugin.lock().is_ok_and(|p| p.is_some())
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    fn ensure_enabled(&self) -> HostResult<()> {
        if self.is_enabled() {
            Ok(())
        } else {
            Err(HostError::SourceDisabled(self.info.id.clone()))
        }
    }

    // Turning a source off releases whatever it had already built rather than
    // waiting for the process to end, so the memory comes back at the moment
    // the user asks for it.
    pub fn set_enabled(&self, enabled: bool) -> HostResult<()> {
        self.enabled.store(enabled, Ordering::Relaxed);

        if !enabled {
            let mut plugin = self.plugin.lock().map_err(|_| HostError::Poisoned)?;
            *plugin = None;
        }

        Ok(())
    }
}

pub struct Registry {
    dir: PathBuf,
    snapshots: Vec<ExtensionSnapshot>,
    sources: HashMap<String, SourceHandle>,
    // Where each extension actually lives. A wasm dropped in by hand keeps its
    // own file name, so `{id}.wasm` is only a guess -- and an extension with no
    // sources has no handle to carry its path, so it is kept here instead.
    wasm_paths: HashMap<String, PathBuf>,
    transport: crate::transport::TransportShared,
}

impl Registry {
    pub fn scan(
        dir: impl AsRef<Path>,
        configs: &HashMap<String, HashMap<String, String>>,
        transport: crate::transport::TransportShared,
    ) -> HostResult<Self> {
        let dir = dir.as_ref().to_path_buf();
        std::fs::create_dir_all(&dir).ok();

        let mut registry = Self {
            dir,
            snapshots: Vec::new(),
            sources: HashMap::new(),
            wasm_paths: HashMap::new(),
            transport,
        };

        let Ok(entries) = std::fs::read_dir(&registry.dir) else {
            return Ok(registry);
        };

        // Sorted because the first extension to claim a source id keeps it, and
        // directory order would let that change from one launch to the next.
        let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        paths.sort();

        for path in paths {
            if path.extension().and_then(|e| e.to_str()) != Some("wasm") {
                continue;
            }
            if let Err(e) = registry.load_from(&path, configs) {
                eprintln!("skipping extension {}: {e}", path.display());
            }
        }

        Ok(registry)
    }

    pub fn install(
        &mut self,
        wasm_path: impl AsRef<Path>,
        configs: &HashMap<String, HashMap<String, String>>,
    ) -> HostResult<ExtensionInfo> {
        let path = wasm_path.as_ref();

        // Read once, so what gets inspected is exactly what gets installed.
        let bytes = std::fs::read(path).map_err(|source| HostError::WasmRead {
            path: path.to_string_lossy().into_owned(),
            source,
        })?;
        let snapshot = ExtensionSnapshot::build_from_bytes(&bytes)?;

        self.install_bytes(&bytes, snapshot, configs)
    }

    /// Installs an extension that is already in memory. `snapshot` must have been
    /// built from these same `bytes`.
    pub fn install_bytes(
        &mut self,
        bytes: &[u8],
        snapshot: ExtensionSnapshot,
        configs: &HashMap<String, HashMap<String, String>>,
    ) -> HostResult<ExtensionInfo> {
        // Before anything touches the disk: the id is about to become a path,
        // and a rejected extension must not be left behind for the next scan.
        self.ensure_admissible(&snapshot)?;

        std::fs::create_dir_all(&self.dir).ok();
        let dest = self.write_files(bytes, &snapshot)?;

        // The same extension previously loaded under another file name would
        // otherwise come back beside the new one on the next scan, and whichever
        // sorts last would win.
        if let Some(old) = self.wasm_paths.get(&snapshot.extension.id)
            && *old != dest
            && old.parent() == Some(self.dir.as_path())
        {
            self.remove_stale(old.clone(), &snapshot.extension.id);
        }

        let info = snapshot.extension.clone();
        self.adopt(snapshot, &dest, configs);

        Ok(info)
    }

    // Best effort: the new build is already in place, so a leftover only costs
    // a skipped duplicate on the next scan. The sidecar named after the id is
    // the new one, never the stale one.
    fn remove_stale(&self, old: PathBuf, extension_id: &str) {
        if let Some(stem) = old.file_stem().and_then(|s| s.to_str())
            && !stem.is_empty()
            && stem != extension_id
        {
            std::fs::remove_file(snapshot::path_for(&self.dir, stem)).ok();
        }
        std::fs::remove_file(&old).ok();
    }

    // Both files are complete on disk before either takes its final name, so a
    // failure part way never damages an extension that was already installed.
    //
    // Installing is the one time the user is waiting on us and can act on a
    // filesystem problem, so a snapshot that cannot be persisted is an error
    // here rather than a silently slower startup forever after.
    fn write_files(&self, bytes: &[u8], snapshot: &ExtensionSnapshot) -> HostResult<PathBuf> {
        static COUNTER: AtomicU64 = AtomicU64::new(0);

        let id = &snapshot.extension.id;
        let wasm = self.dir.join(format!("{id}.wasm"));
        let sidecar = snapshot::path_for(&self.dir, id);

        let unique = format!(
            ".{id}.{}.{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        );
        let wasm_tmp = TempFile(self.dir.join(format!("{unique}.wasm.tmp")));
        let sidecar_tmp = TempFile(self.dir.join(format!("{unique}.json.tmp")));

        let wasm_error = |source| HostError::WasmWrite {
            path: wasm.to_string_lossy().into_owned(),
            source,
        };
        let sidecar_error = |source| HostError::SnapshotWrite {
            path: sidecar.to_string_lossy().into_owned(),
            source,
        };

        let encoded = serde_json::to_vec(snapshot)?;
        wasm_tmp.write(bytes).map_err(wasm_error)?;
        sidecar_tmp.write(&encoded).map_err(sidecar_error)?;

        // The wasm goes last because it is what makes an extension installed. A
        // sidecar on its own is ignored by the scan, and one that does not match
        // the wasm beside it is rebuilt.
        std::fs::rename(&sidecar_tmp.0, &sidecar).map_err(sidecar_error)?;
        if let Err(e) = std::fs::rename(&wasm_tmp.0, &wasm) {
            std::fs::remove_file(&sidecar).ok();
            return Err(wasm_error(e));
        }

        Ok(wasm)
    }

    pub fn set_config(&self, source_id: &str, config: HashMap<String, String>) -> HostResult<()> {
        self.sources
            .get(source_id)
            .ok_or_else(|| HostError::UnknownSource(source_id.to_owned()))?
            .set_config(config)
    }

    fn load_from(
        &mut self,
        path: &Path,
        configs: &HashMap<String, HashMap<String, String>>,
    ) -> HostResult<()> {
        let snapshot = self.snapshot_for(path)?;
        self.ensure_admissible(&snapshot)?;
        self.adopt(snapshot, path, configs);

        Ok(())
    }

    // Saved settings -- credentials included -- are keyed by source id alone, so
    // an extension that could claim another's id would be handed them. The same
    // extension claiming its own ids again is just a reinstall, but claiming one
    // twice in a single build would silently drop a source.
    //
    // The ABI is checked here as well as when a snapshot is built, because one
    // read back from its sidecar may predate this version of the app.
    fn ensure_admissible(&self, snapshot: &ExtensionSnapshot) -> HostResult<()> {
        let extension_id = &snapshot.extension.id;
        validate_extension_id(extension_id)?;
        snapshot::ensure_abi_supported(snapshot.extension.abi_version)?;

        let mut seen = HashSet::new();
        for source in &snapshot.sources {
            if source.info.id.is_empty() {
                return Err(HostError::EmptySourceId(extension_id.clone()));
            }
            if !seen.insert(source.info.id.as_str()) {
                return Err(HostError::SourceIdConflict {
                    source_id: source.info.id.clone(),
                    existing_extension: extension_id.clone(),
                    new_extension: extension_id.clone(),
                });
            }
            if let Some(existing) = self.sources.get(&source.info.id)
                && existing.extension_id != *extension_id
            {
                return Err(HostError::SourceIdConflict {
                    source_id: source.info.id.clone(),
                    existing_extension: existing.extension_id.clone(),
                    new_extension: extension_id.clone(),
                });
            }
        }

        Ok(())
    }

    // Reads the sidecar written at install time, falling back to a rebuild when
    // it is missing or describes a different build of the wasm -- the latter
    // covers an extension updated out of band, whose declarations would
    // otherwise be served stale forever.
    fn snapshot_for(&self, path: &Path) -> HostResult<ExtensionSnapshot> {
        let bytes = std::fs::read(path).map_err(|source| HostError::WasmRead {
            path: path.to_string_lossy().into_owned(),
            source,
        })?;
        let hash = snapshot::digest(&bytes);

        // Keyed on the file name rather than the extension id so a lookup and a
        // write always agree, even for a wasm dropped in under another name.
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let sidecar = snapshot::path_for(&self.dir, &stem);

        if let Some(cached) = ExtensionSnapshot::load_fresh(&sidecar, &hash) {
            return Ok(cached);
        }

        let rebuilt = ExtensionSnapshot::build_from_bytes(&bytes)?;
        if let Err(e) = rebuilt.write(&sidecar) {
            eprintln!("could not cache metadata for {}: {e}", rebuilt.extension.id);
        }

        Ok(rebuilt)
    }

    // Replaces any already-loaded extension of the same id rather than adding to
    // it, so a reinstall does not list the extension twice and a source the new
    // build dropped does not linger. Registering a source only records how to
    // build it; nothing here runs guest code. Callers go through
    // `ensure_admissible` first.
    fn adopt(
        &mut self,
        snapshot: ExtensionSnapshot,
        path: &Path,
        configs: &HashMap<String, HashMap<String, String>>,
    ) {
        let extension_id = snapshot.extension.id.clone();
        let meta = Arc::new(ExtensionMetadata::from_snapshot(
            &snapshot,
            path.to_string_lossy(),
        ));

        let handles: Vec<SourceHandle> = snapshot
            .sources
            .iter()
            .map(|source| SourceHandle {
                info: source.info.clone(),
                extension_id: extension_id.clone(),
                meta: meta.clone(),
                config: Arc::new(Mutex::new(
                    configs.get(&source.info.id).cloned().unwrap_or_default(),
                )),
                transport: self.transport.clone(),
                // The host has no idea which sources the user opted into; the
                // application pushes that in right after loading. Starting open
                // rather than closed means forgetting to costs memory, not a
                // registry where nothing works.
                enabled: Arc::new(AtomicBool::new(true)),
                plugin: Arc::new(Mutex::new(None)),
                // Seeded from the snapshot, which is the source's unconfigured
                // answer. `throttled` reserves before the plugin exists, so the
                // very first call is metered by this -- which is why the static
                // declaration has to be the floor, not the optimistic ceiling.
                limiter: Arc::new(Mutex::new(RateLimiter::new(&source.rate_limits))),
                limits_fresh: Arc::new(AtomicBool::new(false)),
            })
            .collect();

        self.sources.retain(|_, h| h.extension_id != extension_id);
        for handle in handles {
            self.sources.insert(handle.info.id.clone(), handle);
        }
        self.wasm_paths
            .insert(extension_id.clone(), path.to_path_buf());

        match self
            .snapshots
            .iter_mut()
            .find(|s| s.extension.id == extension_id)
        {
            Some(existing) => *existing = snapshot,
            None => self.snapshots.push(snapshot),
        }
    }

    pub fn source(&self, source_id: &str) -> HostResult<SourceHandle> {
        self.sources
            .get(source_id)
            .cloned()
            .ok_or_else(|| HostError::UnknownSource(source_id.to_owned()))
    }

    pub fn sources(&self) -> Vec<SourceInfo> {
        self.sources.values().map(|h| h.info.clone()).collect()
    }

    pub fn loaded_count(&self) -> usize {
        self.sources.values().filter(|h| h.is_loaded()).count()
    }

    // Replaces the whole gate rather than merging, so a source that has lost its
    // preference row ends up off instead of keeping a stale opt-in.
    pub fn set_enabled(&self, enabled: &HashSet<String>) -> HostResult<()> {
        for (id, handle) in &self.sources {
            handle.set_enabled(enabled.contains(id))?;
        }

        Ok(())
    }

    pub fn set_source_enabled(&self, source_id: &str, enabled: bool) -> HostResult<()> {
        self.sources
            .get(source_id)
            .ok_or_else(|| HostError::UnknownSource(source_id.to_owned()))?
            .set_enabled(enabled)
    }

    // Compiled code is the bulk of a loaded source and most of it returns to the
    // OS when dropped, so a source nobody has touched in a while is worth giving
    // up: rebuilding it costs milliseconds on the next call.
    pub fn evict_idle(&self, idle_for: Duration) -> usize {
        self.sources
            .values()
            .filter(|h| h.evict_if_idle(idle_for))
            .count()
    }

    pub fn extensions(&self) -> Vec<ExtensionInfo> {
        self.snapshots.iter().map(|s| s.extension.clone()).collect()
    }

    fn source_snapshot(&self, source_id: &str) -> HostResult<&SourceSnapshot> {
        self.snapshots
            .iter()
            .find_map(|s| s.source(source_id))
            .ok_or_else(|| HostError::UnknownSource(source_id.to_owned()))
    }

    pub fn filters(&self, source_id: &str) -> HostResult<Vec<Filter>> {
        Ok(self.source_snapshot(source_id)?.filters.clone())
    }

    pub fn settings(&self, source_id: &str) -> HostResult<Vec<Setting>> {
        Ok(self.source_snapshot(source_id)?.settings.clone())
    }

    pub fn empty(dir: impl Into<PathBuf>, transport: crate::transport::TransportShared) -> Self {
        Self {
            dir: dir.into(),
            snapshots: Vec::new(),
            sources: HashMap::new(),
            wasm_paths: HashMap::new(),
            transport,
        }
    }

    pub fn call_log(&self) -> &std::sync::Arc<crate::transport::CallLog> {
        &self.transport.log
    }

    pub fn recording(&self) -> &std::sync::Arc<std::sync::atomic::AtomicBool> {
        &self.transport.recording
    }

    pub fn sources_of(&self, extension_id: &str) -> Vec<SourceInfo> {
        self.sources
            .values()
            .filter(|h| h.extension_id == extension_id)
            .map(|h| h.info.clone())
            .collect()
    }

    // The files go before the in-memory entries: a wasm that cannot be removed
    // would otherwise be gone from the registry yet loaded again on the next
    // scan, with nothing left here to retry the uninstall against.
    pub fn uninstall(&mut self, extension_id: &str) -> HostResult<Vec<String>> {
        validate_extension_id(extension_id)?;

        let removed: Vec<String> = self
            .sources
            .iter()
            .filter(|(_, h)| h.extension_id == extension_id)
            .map(|(id, _)| id.clone())
            .collect();

        if removed.is_empty()
            && !self
                .snapshots
                .iter()
                .any(|s| s.extension.id == extension_id)
        {
            return Err(HostError::UnknownSource(extension_id.to_owned()));
        }

        let wasm_path = self
            .wasm_paths
            .get(extension_id)
            .cloned()
            .unwrap_or_else(|| self.dir.join(format!("{extension_id}.wasm")));

        if wasm_path.exists() {
            std::fs::remove_file(&wasm_path).map_err(|source| HostError::WasmRead {
                path: wasm_path.to_string_lossy().into_owned(),
                source,
            })?;
        }

        if let Some(stem) = wasm_path.file_stem().and_then(|s| s.to_str())
            && !stem.is_empty()
        {
            std::fs::remove_file(snapshot::path_for(&self.dir, stem)).ok();
        }
        std::fs::remove_file(snapshot::path_for(&self.dir, extension_id)).ok();

        for id in &removed {
            self.sources.remove(id);
        }
        self.snapshots.retain(|s| s.extension.id != extension_id);
        self.wasm_paths.remove(extension_id);

        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nomanga_core::extension::source::{ABI_MIN_SUPPORTED, ABI_VERSION};

    type Configs = HashMap<String, HashMap<String, String>>;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(tag: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("nomanga-registry-{tag}-{}", std::process::id()));
            std::fs::remove_dir_all(&dir).ok();
            std::fs::create_dir_all(dir.join("extensions")).unwrap();
            Self(dir)
        }

        fn extensions(&self) -> PathBuf {
            self.0.join("extensions")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    // Registering an extension never runs it, so any bytes will do for the wasm
    // this describes.
    fn snapshot(extension_id: &str, source_ids: &[&str]) -> ExtensionSnapshot {
        ExtensionSnapshot {
            extension: ExtensionInfo {
                id: extension_id.into(),
                name: extension_id.into(),
                version: "1.0.0".into(),
                abi_version: ABI_VERSION,
                author: "test".into(),
                website: None,
            },
            sources: source_ids
                .iter()
                .map(|id| SourceSnapshot {
                    info: SourceInfo {
                        id: (*id).into(),
                        name: (*id).into(),
                        version: "1.0.0".into(),
                        language: "en".into(),
                        base_url: "https://example.com".into(),
                        icon_url: None,
                        hosts: vec!["example.com".into()],
                        nsfw: false,
                        challenge: None,
                    },
                    filters: Vec::new(),
                    settings: Vec::new(),
                    rate_limits: Vec::new(),
                })
                .collect(),
            wasm_sha256: snapshot::digest(b"wasm"),
        }
    }

    fn assert_conflict<T>(result: HostResult<T>) {
        match result {
            Err(HostError::SourceIdConflict {
                source_id,
                existing_extension,
                new_extension,
            }) => {
                assert_eq!(source_id, "shared");
                assert_eq!(existing_extension, "first");
                assert_eq!(new_extension, "second");
            }
            Err(e) => panic!("expected a source id conflict, got {e}"),
            Ok(_) => panic!("a source id was taken over"),
        }
    }

    #[test]
    fn extension_ids_cannot_form_a_path() {
        for id in [
            "mainpack",
            "com.example.pack",
            "my_pack-2",
            "console",
            "com0",
            "com10",
            "pack.nul",
        ] {
            assert!(validate_extension_id(id).is_ok(), "rejected {id:?}");
        }

        for id in [
            "",
            "..",
            "../escape",
            "a..b",
            "a/b",
            r"a\b",
            "/etc/x",
            "C:x",
            "a b",
            "a\0",
            "é",
            ".",
            ".hidden",
            "NUL",
            "nul",
            "con.txt",
            "COM1",
            "lpt9.pack",
        ] {
            assert!(
                matches!(validate_extension_id(id), Err(HostError::InvalidExtensionId(ref e)) if e == id),
                "accepted {id:?}"
            );
        }
    }

    #[test]
    fn a_path_like_id_is_rejected_before_anything_is_written() {
        let tmp = TempDir::new("escape");
        let mut registry = Registry::empty(tmp.extensions(), crate::transport::denied());

        let result =
            registry.install_bytes(b"wasm", snapshot("../escape", &["a"]), &Configs::new());

        assert!(matches!(result, Err(HostError::InvalidExtensionId(_))));
        assert!(!tmp.0.join("escape.wasm").exists());
        assert!(!tmp.0.join("escape.json").exists());
        assert!(registry.sources().is_empty());
        assert!(matches!(
            registry.uninstall("../escape"),
            Err(HostError::InvalidExtensionId(_))
        ));
    }

    #[test]
    fn installing_cannot_take_over_another_extensions_source() {
        let tmp = TempDir::new("conflict");
        let configs = Configs::from([(
            "shared".into(),
            HashMap::from([("key".into(), "secret".into())]),
        )]);
        let mut registry = Registry::empty(tmp.extensions(), crate::transport::denied());

        registry
            .install_bytes(b"wasm", snapshot("first", &["shared"]), &configs)
            .unwrap();
        assert_conflict(registry.install_bytes(
            b"wasm",
            snapshot("second", &["fresh", "shared"]),
            &configs,
        ));

        assert_eq!(registry.source("shared").unwrap().extension_id, "first");
        assert!(registry.source("fresh").is_err(), "half of it was adopted");
        assert_eq!(registry.extensions().len(), 1);
        assert!(!tmp.extensions().join("second.wasm").exists());
        assert!(!tmp.extensions().join("second.json").exists());
    }

    #[test]
    fn reinstalling_the_same_extension_replaces_its_sources() {
        let tmp = TempDir::new("reinstall");
        let mut registry = Registry::empty(tmp.extensions(), crate::transport::denied());

        registry
            .install_bytes(
                b"wasm",
                snapshot("first", &["kept", "dropped"]),
                &Configs::new(),
            )
            .unwrap();
        registry
            .install_bytes(
                b"wasm",
                snapshot("first", &["kept", "added"]),
                &Configs::new(),
            )
            .unwrap();

        assert!(registry.source("kept").is_ok());
        assert!(registry.source("added").is_ok());
        assert!(registry.source("dropped").is_err());
        assert_eq!(registry.extensions().len(), 1);
    }

    #[test]
    fn loading_from_disk_rejects_conflicts_and_bad_ids() {
        let tmp = TempDir::new("scan");
        let dir = tmp.extensions();

        // A sidecar matching the wasm's digest is served as is, so nothing here
        // is ever compiled.
        for (stem, snap) in [
            ("a", snapshot("first", &["shared"])),
            ("b", snapshot("second", &["shared"])),
            ("c", snapshot("../escape", &["other"])),
        ] {
            std::fs::write(dir.join(format!("{stem}.wasm")), b"wasm").unwrap();
            snap.write(&snapshot::path_for(&dir, stem)).unwrap();
        }

        let mut registry =
            Registry::scan(&dir, &Configs::new(), crate::transport::denied()).unwrap();

        assert_eq!(registry.extensions().len(), 1);
        assert_eq!(registry.source("shared").unwrap().extension_id, "first");
        assert!(registry.source("other").is_err());

        assert_conflict(registry.load_from(&dir.join("b.wasm"), &Configs::new()));
        assert!(matches!(
            registry.load_from(&dir.join("c.wasm"), &Configs::new()),
            Err(HostError::InvalidExtensionId(_))
        ));
    }

    // A wasm dropped in by hand under a name other than its id, with the
    // sidecar the scan would have written beside it.
    fn drop_in(dir: &Path, stem: &str, snap: ExtensionSnapshot) {
        std::fs::write(dir.join(format!("{stem}.wasm")), b"wasm").unwrap();
        snap.write(&snapshot::path_for(dir, stem)).unwrap();
    }

    #[test]
    fn uninstalling_removes_a_differently_named_wasm_and_its_sidecar() {
        let tmp = TempDir::new("uninstall-renamed");
        let dir = tmp.extensions();
        drop_in(&dir, "renamed", snapshot("pack", &["a"]));
        drop_in(&dir, "empty-file", snapshot("empty", &[]));

        let mut registry =
            Registry::scan(&dir, &Configs::new(), crate::transport::denied()).unwrap();
        assert_eq!(registry.extensions().len(), 2);

        assert_eq!(registry.uninstall("pack").unwrap(), ["a"]);
        assert!(registry.uninstall("empty").unwrap().is_empty());

        assert!(files_in(&dir).is_empty(), "left {:?}", files_in(&dir));
        assert!(registry.extensions().is_empty());
        assert!(registry.sources().is_empty());
        assert!(matches!(
            registry.uninstall("pack"),
            Err(HostError::UnknownSource(_))
        ));
    }

    #[test]
    fn a_failed_uninstall_keeps_the_extension_registered() {
        let tmp = TempDir::new("uninstall-fails");
        let dir = tmp.extensions();
        let mut registry = Registry::empty(&dir, crate::transport::denied());
        registry
            .install_bytes(b"wasm", snapshot("pack", &["a"]), &Configs::new())
            .unwrap();

        // A non-empty directory where the wasm was cannot be removed as a file.
        let wasm = dir.join("pack.wasm");
        std::fs::remove_file(&wasm).unwrap();
        std::fs::create_dir_all(wasm.join("occupied")).unwrap();

        assert!(matches!(
            registry.uninstall("pack"),
            Err(HostError::WasmRead { .. })
        ));
        assert!(registry.source("a").is_ok());
        assert_eq!(registry.extensions().len(), 1);
        assert!(dir.join("pack.json").exists());

        std::fs::remove_dir_all(&wasm).unwrap();
        assert_eq!(registry.uninstall("pack").unwrap(), ["a"]);
        assert!(registry.source("a").is_err());
        assert!(files_in(&dir).is_empty());
    }

    #[test]
    fn reinstalling_cleans_up_a_differently_named_wasm() {
        let tmp = TempDir::new("reinstall-renamed");
        let dir = tmp.extensions();
        drop_in(&dir, "renamed", snapshot("pack", &["a"]));

        let mut registry =
            Registry::scan(&dir, &Configs::new(), crate::transport::denied()).unwrap();
        registry
            .install_bytes(b"wasm", snapshot("pack", &["a", "b"]), &Configs::new())
            .unwrap();

        assert_eq!(files_in(&dir), ["pack.json", "pack.wasm"]);
        assert_eq!(registry.extensions().len(), 1);
        assert!(registry.source("b").is_ok());

        assert_eq!(registry.uninstall("pack").unwrap().len(), 2);
        assert!(files_in(&dir).is_empty());
    }

    #[test]
    fn retry_after_is_clamped() {
        assert_eq!(backoff_for(None), BLIND_BACKOFF);
        assert_eq!(backoff_for(Some(0)), BLIND_BACKOFF);
        assert_eq!(backoff_for(Some(1)), Duration::from_secs(1));
        assert_eq!(backoff_for(Some(300)), MAX_BACKOFF);
        assert_eq!(backoff_for(Some(301)), MAX_BACKOFF);
        assert_eq!(backoff_for(Some(u32::MAX)), MAX_BACKOFF);
    }

    #[test]
    fn a_cached_sidecar_cannot_bypass_the_abi_check() {
        let tmp = TempDir::new("abi");
        let dir = tmp.extensions();

        for (stem, abi) in [("old", ABI_MIN_SUPPORTED - 1), ("new", ABI_VERSION + 1)] {
            let mut snap = snapshot(stem, &[stem]);
            snap.extension.abi_version = abi;
            std::fs::write(dir.join(format!("{stem}.wasm")), b"wasm").unwrap();
            snap.write(&snapshot::path_for(&dir, stem)).unwrap();
        }

        let mut registry =
            Registry::scan(&dir, &Configs::new(), crate::transport::denied()).unwrap();

        assert!(registry.extensions().is_empty());
        assert!(matches!(
            registry.load_from(&dir.join("old.wasm"), &Configs::new()),
            Err(HostError::AbiTooOld { .. })
        ));
        assert!(matches!(
            registry.load_from(&dir.join("new.wasm"), &Configs::new()),
            Err(HostError::AbiTooNew { .. })
        ));
    }

    #[test]
    fn source_ids_must_be_present_and_unique_within_an_extension() {
        let tmp = TempDir::new("source-ids");
        let mut registry = Registry::empty(tmp.extensions(), crate::transport::denied());

        assert!(matches!(
            registry.install_bytes(b"wasm", snapshot("pack", &["a", ""]), &Configs::new()),
            Err(HostError::EmptySourceId(id)) if id == "pack"
        ));
        assert!(matches!(
            registry.install_bytes(b"wasm", snapshot("pack", &["a", "b", "a"]), &Configs::new()),
            Err(HostError::SourceIdConflict { source_id, .. }) if source_id == "a"
        ));
        assert!(registry.sources().is_empty());
        assert!(files_in(&tmp.extensions()).is_empty());
    }

    fn files_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    // The smallest module that answers the calls a snapshot makes. Extism takes
    // the text format as is, so no built extension is needed.
    fn guest(extension_id: &str) -> Vec<u8> {
        let info = serde_json::to_string(&snapshot(extension_id, &[]).extension).unwrap();
        format!(
            r#"(module
  (import "extism:host/env" "alloc" (func $alloc (param i64) (result i64)))
  (import "extism:host/env" "store_u8" (func $store (param i64 i32)))
  (import "extism:host/env" "output_set" (func $output (param i64 i64)))
  (memory (export "memory") 1)
  (data (i32.const 0) "[]")
  (data (i32.const 16) "{data}")
  (func $reply (param $at i32) (param $len i32)
    (local $out i64) (local $i i32)
    (local.set $out (call $alloc (i64.extend_i32_u (local.get $len))))
    (loop $next
      (call $store
        (i64.add (local.get $out) (i64.extend_i32_u (local.get $i)))
        (i32.load8_u (i32.add (local.get $at) (local.get $i))))
      (local.set $i (i32.add (local.get $i) (i32.const 1)))
      (br_if $next (i32.lt_u (local.get $i) (local.get $len))))
    (call $output (local.get $out) (i64.extend_i32_u (local.get $len))))
  (func (export "get_extension") (result i32)
    (call $reply (i32.const 16) (i32.const {len})) (i32.const 0))
  (func (export "get_sources") (result i32)
    (call $reply (i32.const 0) (i32.const 2)) (i32.const 0)))"#,
            data = info.replace('"', "\\22"),
            len = info.len(),
        )
        .into_bytes()
    }

    #[test]
    fn reinstalling_from_the_installed_file_keeps_it_intact() {
        let tmp = TempDir::new("self-install");
        let wasm = guest("pack");
        let incoming = tmp.0.join("incoming.wasm");
        std::fs::write(&incoming, &wasm).unwrap();

        let mut registry = Registry::empty(tmp.extensions(), crate::transport::denied());
        registry.install(&incoming, &Configs::new()).unwrap();

        let installed = tmp.extensions().join("pack.wasm");
        let info = registry.install(&installed, &Configs::new()).unwrap();

        assert_eq!(info.id, "pack");
        assert_eq!(std::fs::read(&installed).unwrap(), wasm);
        assert_eq!(files_in(&tmp.extensions()), ["pack.json", "pack.wasm"]);
        assert!(
            ExtensionSnapshot::load_fresh(
                &snapshot::path_for(&tmp.extensions(), "pack"),
                &snapshot::digest(&wasm)
            )
            .is_some(),
            "the sidecar does not describe the installed wasm"
        );
    }

    #[test]
    fn a_failed_install_leaves_nothing_behind() {
        let tmp = TempDir::new("failed-install");
        // A directory in the way is something no rename of a file can replace.
        let blocker = tmp.extensions().join("pack.wasm");
        std::fs::create_dir_all(blocker.join("occupied")).unwrap();

        let mut registry = Registry::empty(tmp.extensions(), crate::transport::denied());
        let result = registry.install_bytes(b"wasm", snapshot("pack", &["a"]), &Configs::new());

        assert!(matches!(result, Err(HostError::WasmWrite { .. })));
        assert_eq!(files_in(&tmp.extensions()), ["pack.wasm"]);
        assert!(registry.sources().is_empty());
    }

    fn installed_source(tmp: &TempDir) -> SourceHandle {
        let mut registry = Registry::empty(tmp.extensions(), crate::transport::denied());
        registry
            .install_bytes(b"wasm", snapshot("pack", &["a"]), &Configs::new())
            .unwrap();
        registry.source("a").unwrap()
    }

    #[test]
    fn a_disabled_source_neither_waits_nor_spends_its_budget() {
        let tmp = TempDir::new("disabled-throttle");
        let handle = installed_source(&tmp);
        handle.set_enabled(false).unwrap();

        for _ in 0..3 {
            assert!(matches!(
                handle.throttled(SourceMethod::Search, |_| Ok(())),
                Err(HostError::SourceDisabled(_))
            ));
        }

        let wait = handle.limiter.lock().unwrap().reserve(SourceMethod::Search);
        assert!(wait.is_zero(), "a refused call used up the budget");
    }

    #[test]
    fn a_source_disabled_while_a_call_queues_is_not_built() {
        let tmp = TempDir::new("disabled-queue");
        let handle = installed_source(&tmp);

        let result = std::thread::scope(|s| {
            let guard = handle.plugin.lock().unwrap();
            let queued = s.spawn(|| handle.with_plugin(|_| Ok(())));
            // Long enough for the call to get past its first check and park on
            // the lock held here.
            std::thread::sleep(Duration::from_millis(100));
            handle.enabled.store(false, Ordering::Relaxed);
            drop(guard);
            queued.join().unwrap()
        });

        assert!(matches!(result, Err(HostError::SourceDisabled(_))));
    }
}
