use super::hook::{non_empty, run_hook};
use super::state::SyncState;
use super::status::{Manifest, MANIFEST, read_manifest};
use crate::backup::{self, Backup, ExtensionRef, ImportMode, ImportReport};
use crate::error::{ServiceError, ServiceResult};
use crate::now;
use crate::settings::Settings;
use sqlx::SqlitePool;
use std::path::{Component, Path};

pub(super) const KEEP_PER_DEVICE: usize = 5;

pub async fn push(
    pool: &SqlitePool,
    settings: &Settings,
    state: &mut SyncState,
    app_version: &str,
    extensions: Vec<ExtensionRef>,
) -> ServiceResult<Manifest> {
    let folder = state.folder.clone().ok_or(ServiceError::SyncNotConfigured)?;
    std::fs::create_dir_all(&folder)?;

    let snapshot = backup::export(pool, settings, app_version, extensions).await?;

    let created_at = snapshot.created_at;
    let file = format!(
        "nomanga-{}-{}.backup",
        safe(&state.device_name),
        created_at.format("%Y%m%dT%H%M%SZ")
    );

    let manifest_path = folder.join(MANIFEST);
    let previous = match std::fs::read(&manifest_path) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let previous_file = previous
        .as_deref()
        .and_then(|bytes| serde_json::from_slice::<Manifest>(bytes).ok())
        .map(|m| m.file);
    let snapshot_existed = folder.join(&file).exists();

    backup::write_file(&folder.join(&file), &snapshot)?;

    let manifest = Manifest {
        device_id: state.device_id.clone(),
        device_name: state.device_name.clone(),
        created_at,
        app_version: app_version.to_owned(),
        file,
    };

    let json = serde_json::to_string_pretty(&manifest)?;
    crate::atomic::write(&manifest_path, json.as_bytes())?;

    // Upload last, and only record the push if it succeeded: a snapshot that
    // never reached the remote is not a push, and marking it as one would make
    // the other device's "you have newer local work" warning lie.
    if let Some(command) = non_empty(&state.post_push_command)
        && let Err(err) = run_hook("post-push", command, &folder).await
    {
        match &previous {
            Some(bytes) => {
                crate::atomic::write(&manifest_path, bytes).ok();
            }
            None => {
                std::fs::remove_file(&manifest_path).ok();
            }
        }
        if !snapshot_existed && previous_file.as_deref() != Some(manifest.file.as_str()) {
            std::fs::remove_file(folder.join(&manifest.file)).ok();
        }
        return Err(err);
    }

    prune(&folder, &state.device_name, &manifest.file);

    state.last_push_at = Some(created_at);

    Ok(manifest)
}

pub async fn pull(
    pool: &SqlitePool,
    state: &mut SyncState,
    installed_extensions: &[String],
) -> ServiceResult<(Backup, ImportReport)> {
    let folder = state.folder.clone().ok_or(ServiceError::SyncNotConfigured)?;

    // Download first, and abort on failure before the import touches the
    // database — otherwise a failed fetch would replace the library with a
    // stale snapshot, or none at all.
    if let Some(command) = non_empty(&state.pre_pull_command) {
        std::fs::create_dir_all(&folder)?;
        run_hook("pre-pull", command, &folder).await?;
    }

    let manifest = read_manifest(&folder)?.ok_or(ServiceError::SyncNoSnapshot)?;
    let file = snapshot_file_name(&manifest.file)?;
    let snapshot = backup::read_file(&folder.join(file))?;

    // Replace, not merge: a pull means "make this device match the snapshot".
    // Merging is what push/pull exists to avoid needing.
    let report = backup::import(pool, &snapshot, ImportMode::Replace, installed_extensions).await?;

    state.last_pull_at = Some(now());

    Ok((snapshot, report))
}

pub(super) fn safe(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let trimmed = cleaned.trim_matches('-').to_owned();
    if trimmed.is_empty() {
        "device".to_owned()
    } else {
        trimmed
    }
}

pub(super) fn snapshot_file_name(file: &str) -> ServiceResult<&str> {
    let invalid = || ServiceError::SyncInvalidManifest {
        file: file.to_owned(),
    };

    let components: Vec<_> = Path::new(file).components().collect();
    let [Component::Normal(name)] = components.as_slice() else {
        return Err(invalid());
    };

    match name.to_str() {
        Some(name)
            if name.len() > BACKUP_EXT.len()
                && name.ends_with(BACKUP_EXT)
                && !name.contains(['/', '\\', ':']) =>
        {
            Ok(name)
        }
        _ => Err(invalid()),
    }
}

const BACKUP_EXT: &str = ".backup";

fn is_snapshot_of(name: &str, prefix: &str) -> bool {
    let Some(stamp) = name
        .strip_prefix(prefix)
        .and_then(|rest| rest.strip_suffix(BACKUP_EXT))
    else {
        return false;
    };

    let b = stamp.as_bytes();
    b.len() == 16
        && b[..8].iter().all(u8::is_ascii_digit)
        && b[8] == b'T'
        && b[9..15].iter().all(u8::is_ascii_digit)
        && b[15] == b'Z'
}

pub(super) fn prune(folder: &Path, device_name: &str, keep_file: &str) {
    let prefix = format!("nomanga-{}-", safe(device_name));

    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };

    let mut older: Vec<_> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|name| name != keep_file && is_snapshot_of(name, &prefix))
        .collect();

    older.sort();

    let excess = older.len().saturating_sub(KEEP_PER_DEVICE.saturating_sub(1));
    for name in &older[..excess] {
        std::fs::remove_file(folder.join(name)).ok();
    }
}
