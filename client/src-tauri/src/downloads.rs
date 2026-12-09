use nomanga_core::extension::query::ChapterRef;
use nomanga_core::extension::rate_limit::SourceMethod;
use nomanga_dto::settings::system::{
    DEFAULT_CONCURRENT_DOWNLOADS, MAX_CONCURRENT_DOWNLOADS, MIN_CONCURRENT_DOWNLOADS,
};
use nomanga_host::registry::Registry;
use nomanga_services::downloads::{self, PageFile};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio::sync::{mpsc, watch, Notify};
use tokio::task::JoinSet;

use crate::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DownloadState {
    Queued,
    Downloading,
    Done,
    Failed,
    Cancelled,
}

pub const DOWNLOAD_PROGRESS: &str = "download-progress";

const MAX_PAGE_BYTES: usize = 32 * 1024 * 1024;

const LIMIT_RECHECK: Duration = Duration::from_secs(1);

pub(crate) fn has_empty_id(ids: &[&str]) -> bool {
    ids.iter().any(|id| id.trim().is_empty())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub source_id: String,
    pub manga_id: String,
    pub manga_title: String,
    pub chapter_id: String,
    pub title: String,
    pub state: DownloadState,
    pub done: u32,
    pub total: u32,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DownloadTarget {
    pub chapter_id: String,
    pub title: String,
}

#[derive(Clone)]
struct Job {
    source_id: String,
    manga_id: String,
    manga_title: String,
    target: DownloadTarget,
}

type Key = (String, String, String);

// One lock over both, so "is it live" and "was it cancelled" can never be read
// from two different moments.
struct QueueState {
    live: Vec<DownloadProgress>,
    cancelled: HashSet<Key>,
}

type Queue = Arc<Mutex<QueueState>>;

fn position(live: &[DownloadProgress], key: &Key) -> Option<usize> {
    live.iter()
        .position(|p| p.source_id == key.0 && p.manga_id == key.1 && p.chapter_id == key.2)
}

fn is_terminal(state: &DownloadState) -> bool {
    matches!(
        state,
        DownloadState::Done | DownloadState::Failed | DownloadState::Cancelled
    )
}

fn is_cancelled(queue: &Queue, key: &Key) -> bool {
    queue.lock().unwrap().cancelled.contains(key)
}

// The check and the insert share one lock: two callers queueing the same
// chapter at once must not both get through to the worker. A cancel mark left
// from an earlier attempt is cleared, or the retry would stop before starting.
fn admit(queue: &Queue, key: &Key, progress: &DownloadProgress) -> bool {
    let mut state = queue.lock().unwrap();
    if position(&state.live, key).is_some() {
        return false;
    }
    state.cancelled.remove(key);
    state.live.push(progress.clone());
    true
}

fn mark_cancelled(queue: &Queue, key: Key) -> bool {
    let mut state = queue.lock().unwrap();
    if position(&state.live, &key).is_none() {
        return false;
    }
    state.cancelled.insert(key);
    true
}

pub struct DownloadManager {
    app: AppHandle,
    tx: mpsc::UnboundedSender<Job>,
    queue: Queue,
    paused: watch::Sender<bool>,
    cancel_notify: Arc<Notify>,
}

impl DownloadManager {
    pub fn new(app: AppHandle, downloads_dir: PathBuf, jar: Arc<reqwest::cookie::Jar>) -> Self {
        let (tx, rx) = mpsc::unbounded_channel();
        let queue: Queue = Arc::new(Mutex::new(QueueState {
            live: Vec::new(),
            cancelled: HashSet::new(),
        }));
        let (paused, paused_rx) = watch::channel(false);
        let cancel_notify = Arc::new(Notify::new());

        let client = crate::net::no_redirect_client(jar);

        tauri::async_runtime::spawn(worker(
            app.clone(),
            rx,
            downloads_dir,
            client,
            queue.clone(),
            paused_rx,
            cancel_notify.clone(),
        ));

        Self {
            app,
            tx,
            queue,
            paused,
            cancel_notify,
        }
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.send_replace(paused);
    }

    pub fn is_paused(&self) -> bool {
        *self.paused.borrow()
    }

    pub fn snapshot(&self) -> Vec<DownloadProgress> {
        self.queue.lock().unwrap().live.clone()
    }

    pub fn cancel(&self, source_id: String, manga_id: String, chapter_id: String) {
        if mark_cancelled(&self.queue, (source_id, manga_id, chapter_id)) {
            self.cancel_notify.notify_waiters();
        }
    }

    pub fn cancel_all(&self) {
        {
            let mut state = self.queue.lock().unwrap();
            let keys: Vec<Key> = state
                .live
                .iter()
                .map(|p| {
                    (
                        p.source_id.clone(),
                        p.manga_id.clone(),
                        p.chapter_id.clone(),
                    )
                })
                .collect();
            state.cancelled.extend(keys);
        }
        self.cancel_notify.notify_waiters();
    }

    pub fn enqueue(
        &self,
        source_id: String,
        manga_id: String,
        manga_title: String,
        targets: Vec<DownloadTarget>,
    ) {
        if has_empty_id(&[&source_id, &manga_id]) {
            return;
        }

        for target in targets {
            if has_empty_id(&[&target.chapter_id]) {
                continue;
            }

            let key = (
                source_id.clone(),
                manga_id.clone(),
                target.chapter_id.clone(),
            );

            let progress = DownloadProgress {
                source_id: source_id.clone(),
                manga_id: manga_id.clone(),
                manga_title: manga_title.clone(),
                chapter_id: target.chapter_id.clone(),
                title: target.title.clone(),
                state: DownloadState::Queued,
                done: 0,
                total: 0,
                error: None,
            };

            if !admit(&self.queue, &key, &progress) {
                continue;
            }

            let _ = tauri::Emitter::emit(&self.app, DOWNLOAD_PROGRESS, &progress);

            let _ = self.tx.send(Job {
                source_id: source_id.clone(),
                manga_id: manga_id.clone(),
                manga_title: manga_title.clone(),
                target,
            });
        }
    }
}

pub async fn restore(app: AppHandle) {
    let pool = app.state::<AppState>().pool.clone();

    let Ok(pending) = downloads::pending_downloads(&pool).await else {
        return;
    };

    let manager = &app.state::<AppState>().downloads;
    let mut index = 0;

    while index < pending.len() {
        let head = &pending[index];
        let mut targets = Vec::new();

        while let Some(entry) = pending.get(index) {
            if entry.source_id != head.source_id || entry.manga_id != head.manga_id {
                break;
            }
            targets.push(DownloadTarget {
                chapter_id: entry.chapter_id.clone(),
                title: entry.title.clone(),
            });
            index += 1;
        }

        manager.enqueue(
            head.source_id.clone(),
            head.manga_id.clone(),
            head.manga_title.clone(),
            targets,
        );
    }
}

async fn wait_until_cancelled(state: &Queue, cancel_notify: &Notify, key: &Key) {
    loop {
        // Armed before the check, so a cancel between the two is not missed.
        let notified = cancel_notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();

        if state.lock().unwrap().cancelled.contains(key) {
            return;
        }

        notified.await;
    }
}

// Returns true if the job was cancelled, whether or not it ever had to wait.
async fn wait_unpaused_or_cancelled(
    paused: &mut watch::Receiver<bool>,
    state: &Queue,
    cancel_notify: &Notify,
    key: &Key,
) -> bool {
    loop {
        let notified = cancel_notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();

        if is_cancelled(state, key) {
            return true;
        }
        if !*paused.borrow() {
            return false;
        }

        tokio::select! {
            changed = paused.changed() => {
                if changed.is_err() {
                    return is_cancelled(state, key);
                }
            }
            _ = &mut notified => {}
        }
    }
}

const MAX_PER_SOURCE: usize = 2;

fn pick_next<'a>(
    pending: impl Iterator<Item = &'a str>,
    per_source: &HashMap<String, usize>,
    limit: usize,
) -> Option<usize> {
    let in_flight: usize = per_source.values().sum();
    if in_flight >= limit {
        return None;
    }

    pending.enumerate().find_map(|(index, source_id)| {
        (per_source.get(source_id).copied().unwrap_or(0) < MAX_PER_SOURCE).then_some(index)
    })
}

fn job_key(job: &Job) -> Key {
    (
        job.source_id.clone(),
        job.manga_id.clone(),
        job.target.chapter_id.clone(),
    )
}

fn concurrency_limit(app: &AppHandle) -> usize {
    let configured = app
        .state::<AppState>()
        .settings
        .read()
        .map(|s| s.system.concurrent_downloads)
        .unwrap_or(DEFAULT_CONCURRENT_DOWNLOADS);

    configured.clamp(MIN_CONCURRENT_DOWNLOADS, MAX_CONCURRENT_DOWNLOADS) as usize
}

fn release(per_source: &mut HashMap<String, usize>, source_id: &str) {
    if let Some(count) = per_source.get_mut(source_id) {
        *count = count.saturating_sub(1);
        if *count == 0 {
            per_source.remove(source_id);
        }
    }
}

async fn worker(
    app: AppHandle,
    mut rx: mpsc::UnboundedReceiver<Job>,
    downloads_dir: PathBuf,
    client: reqwest::Client,
    queue: Queue,
    paused: watch::Receiver<bool>,
    cancel_notify: Arc<Notify>,
) {
    let mut pending: VecDeque<Job> = VecDeque::new();
    let mut running: HashMap<tokio::task::Id, Job> = HashMap::new();
    let mut per_source: HashMap<String, usize> = HashMap::new();
    let mut tasks: JoinSet<()> = JoinSet::new();

    loop {
        let cancelled = cancel_notify.notified();
        tokio::pin!(cancelled);
        cancelled.as_mut().enable();

        while let Ok(job) = rx.try_recv() {
            if !has_empty_id(&[&job.source_id, &job.manga_id, &job.target.chapter_id]) {
                pending.push_back(job);
            }
        }

        if !pending.is_empty() {
            let (gone, kept): (VecDeque<Job>, VecDeque<Job>) = pending
                .drain(..)
                .partition(|job| is_cancelled(&queue, &job_key(job)));
            pending = kept;

            for job in gone {
                settle(&app, &queue, &job, Err(Stopped::Cancelled)).await;
            }
        }

        let limit = concurrency_limit(&app);
        while let Some(index) = pick_next(
            pending.iter().map(|job| job.source_id.as_str()),
            &per_source,
            limit,
        ) {
            let Some(job) = pending.remove(index) else {
                break;
            };

            *per_source.entry(job.source_id.clone()).or_default() += 1;

            let handle = tasks.spawn(run_job(
                app.clone(),
                downloads_dir.clone(),
                client.clone(),
                queue.clone(),
                paused.clone(),
                cancel_notify.clone(),
                job.clone(),
            ));
            running.insert(handle.id(), job);
        }

        let waiting_on_slot = !pending.is_empty() && !tasks.is_empty();

        tokio::select! {
            joined = tasks.join_next_with_id(), if !tasks.is_empty() => {
                let Some(joined) = joined else { continue };

                let (id, panicked) = match joined {
                    Ok((id, ())) => (id, false),
                    Err(err) => (err.id(), true),
                };

                if let Some(job) = running.remove(&id) {
                    release(&mut per_source, &job.source_id);

                    if panicked {
                        let failure = Stopped::Failed("the download task stopped unexpectedly".to_owned());
                        settle(&app, &queue, &job, Err(failure)).await;
                    }
                }
            }
            received = rx.recv() => {
                match received {
                    Some(job) => {
                        if !has_empty_id(&[&job.source_id, &job.manga_id, &job.target.chapter_id]) {
                            pending.push_back(job);
                        }
                    }
                    None => break,
                }
            }
            _ = &mut cancelled => {}
            _ = tokio::time::sleep(LIMIT_RECHECK), if waiting_on_slot => {}
        }
    }
}

async fn run_job(
    app: AppHandle,
    downloads_dir: PathBuf,
    client: reqwest::Client,
    queue: Queue,
    mut paused: watch::Receiver<bool>,
    cancel_notify: Arc<Notify>,
    job: Job,
) {
    let key = job_key(&job);

    let outcome = if wait_unpaused_or_cancelled(&mut paused, &queue, &cancel_notify, &key).await {
        Err(Stopped::Cancelled)
    } else {
        process(
            &app,
            &downloads_dir,
            &client,
            &queue,
            &key,
            &job,
            &mut paused,
            &cancel_notify,
        )
        .await
    };

    settle(&app, &queue, &job, outcome).await;
}

// The chapter is settled either way — a failure is reported to the user to
// retry, not carried over to the next launch. Forgotten while the key is still
// live, so a re-queue racing this is deduplicated rather than having its
// pending row deleted from under it.
async fn settle(app: &AppHandle, queue: &Queue, job: &Job, outcome: Result<u32, Stopped>) {
    let key = job_key(job);

    let pool = app.state::<AppState>().pool.clone();
    let _ = downloads::forget_pending(&pool, &job.source_id, &job.manga_id, &job.target.chapter_id)
        .await;

    {
        let mut state = queue.lock().unwrap();
        if let Some(index) = position(&state.live, &key) {
            state.live.remove(index);
        }
        state.cancelled.remove(&key);
    }

    // Only after the queue and the pending row are clear, so a Retry the UI
    // offers on this event is admitted.
    let (state, done, total, error) = match outcome {
        Ok(total) => (DownloadState::Done, total, total, None),
        Err(Stopped::Cancelled) => (DownloadState::Cancelled, 0, 0, None),
        Err(Stopped::Failed(err)) => (DownloadState::Failed, 0, 0, Some(err)),
    };

    emit(
        app,
        queue,
        &job.source_id,
        &job.manga_id,
        &job.manga_title,
        &job.target.chapter_id,
        &job.target.title,
        state,
        done,
        total,
        error,
    );
}

enum Stopped {
    Cancelled,
    Failed(String),
}

impl From<String> for Stopped {
    fn from(message: String) -> Self {
        Self::Failed(message)
    }
}

fn random_suffix() -> Result<String, String> {
    let mut buf = [0u8; 8];
    getrandom::fill(&mut buf).map_err(|e| format!("no system entropy: {e}"))?;
    Ok(buf.iter().map(|b| format!("{b:02x}")).collect())
}

#[allow(clippy::too_many_arguments)]
async fn process(
    app: &AppHandle,
    downloads_dir: &Path,
    client: &reqwest::Client,
    queue: &Queue,
    key: &Key,
    job: &Job,
    paused: &mut watch::Receiver<bool>,
    cancel_notify: &Arc<Notify>,
) -> Result<u32, Stopped> {
    let state = app.state::<AppState>();
    let pool = state.pool.clone();
    let registry = state.registry.clone();

    let (source_id, manga_id, chapter_id) = (
        job.source_id.clone(),
        job.manga_id.clone(),
        job.target.chapter_id.clone(),
    );

    let pages = fetch_page_list(&registry, &source_id, &manga_id, &chapter_id).await?;
    if is_cancelled(queue, key) {
        return Err(Stopped::Cancelled);
    }

    let base_url = source_base_url(&registry, &source_id);
    let total = pages.len() as u32;

    let progress = |state: DownloadState, done: u32| {
        emit(
            app,
            queue,
            &source_id,
            &manga_id,
            &job.manga_title,
            &chapter_id,
            &job.target.title,
            state,
            done,
            total,
            None,
        );
    };

    progress(DownloadState::Downloading, 0);

    // Pages land in a sibling directory and only replace the chapter once all
    // of them are in, so a failed or cancelled re-download never touches a
    // copy that already works. The directory's own name is reused because it
    // is already sanitised.
    let chapter_dir = downloads::chapter_dir(downloads_dir, &source_id, &manga_id, &chapter_id);
    let parent = chapter_dir.parent().unwrap_or(downloads_dir);
    let dir_name = chapter_dir
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let suffix = random_suffix()?;
    let staging = parent.join(format!(".part-{dir_name}-{suffix}"));
    let backup = parent.join(format!(".old-{dir_name}-{suffix}"));

    tokio::fs::create_dir_all(&staging)
        .await
        .map_err(|e| e.to_string())?;

    let staged = async {
        let mut files = Vec::with_capacity(pages.len());
        let mut total_bytes = 0u64;

        for (index, page) in pages.iter().enumerate() {
            if wait_unpaused_or_cancelled(paused, queue, cancel_notify, key).await {
                return Err(Stopped::Cancelled);
            }

            let fetched = tokio::select! {
                fetched = crate::net::get_public_image(
                    client,
                    &page.image_url,
                    (!base_url.is_empty()).then_some(base_url.as_str()),
                    MAX_PAGE_BYTES,
                ) => fetched,
                _ = wait_until_cancelled(queue, cancel_notify, key) => {
                    return Err(Stopped::Cancelled);
                }
            };
            let (bytes, content_type) = fetched.map_err(|e| e.to_string())?;
            let ext = pick_extension(&page.image_url, content_type.as_deref(), &bytes);

            let file_name = format!("{:04}.{ext}", page.number);
            tokio::fs::write(staging.join(&file_name), &bytes)
                .await
                .map_err(|e| e.to_string())?;

            // Recorded against where the file will live once swapped in.
            let file = chapter_dir.join(&file_name);
            let rel = file
                .strip_prefix(downloads_dir)
                .unwrap_or(&file)
                .to_string_lossy()
                .into_owned();

            total_bytes += bytes.len() as u64;
            files.push(PageFile {
                number: page.number,
                path: rel,
            });

            progress(DownloadState::Downloading, index as u32 + 1);
        }

        if is_cancelled(queue, key) {
            return Err(Stopped::Cancelled);
        }

        Ok((files, total_bytes))
    }
    .await;

    let (files, total_bytes) = match staged {
        Ok(staged) => staged,
        Err(stopped) => {
            tokio::fs::remove_dir_all(&staging).await.ok();
            return Err(stopped);
        }
    };

    swap_into_place(&staging, &chapter_dir, &backup, || async {
        downloads::record_chapter(
            &pool,
            &source_id,
            &manga_id,
            &chapter_id,
            &job.target.title,
            &files,
            total_bytes,
        )
        .await
        .map_err(|e| e.to_string())
    })
    .await?;

    Ok(total)
}

// Moves `staging` to `chapter_dir`, keeping any previous copy at `backup` until
// `record` succeeds, and putting it back if anything after the move fails.
// Leaves neither `staging` nor `backup` behind on any path.
async fn swap_into_place<F, Fut>(
    staging: &Path,
    chapter_dir: &Path,
    backup: &Path,
    record: F,
) -> Result<(), String>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
{
    let had_old = tokio::fs::try_exists(chapter_dir).await.unwrap_or(false);

    if had_old {
        if let Err(e) = tokio::fs::rename(chapter_dir, backup).await {
            tokio::fs::remove_dir_all(staging).await.ok();
            return Err(e.to_string());
        }
    }

    if let Err(e) = tokio::fs::rename(staging, chapter_dir).await {
        if had_old {
            tokio::fs::rename(backup, chapter_dir).await.ok();
        }
        tokio::fs::remove_dir_all(staging).await.ok();
        return Err(e.to_string());
    }

    if let Err(e) = record().await {
        tokio::fs::remove_dir_all(chapter_dir).await.ok();
        if had_old {
            tokio::fs::rename(backup, chapter_dir).await.ok();
        }
        return Err(e);
    }

    if had_old {
        tokio::fs::remove_dir_all(backup).await.ok();
    }

    Ok(())
}

async fn fetch_page_list(
    registry: &Arc<RwLock<Registry>>,
    source_id: &str,
    manga_id: &str,
    chapter_id: &str,
) -> Result<Vec<nomanga_core::data::chapter::Page>, String> {
    let handle = registry
        .read()
        .map_err(|_| "registry poisoned".to_string())?
        .source(source_id)
        .map_err(|e| e.to_string())?;

    let sid = source_id.to_owned();
    let chapter = ChapterRef {
        manga_id: manga_id.to_owned(),
        chapter_id: chapter_id.to_owned(),
    };

    tokio::task::spawn_blocking(move || {
        handle.throttled(SourceMethod::Pages, |ext| ext.pages(&sid, chapter))
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

pub fn source_base_url(registry: &Arc<RwLock<Registry>>, source_id: &str) -> String {
    let declared = registry
        .read()
        .ok()
        .and_then(|r| r.source(source_id).ok())
        .map(|h| h.info.base_url)
        .unwrap_or_default();

    as_referer(declared)
}

pub(crate) fn as_referer(declared: String) -> String {
    declared
        .parse::<reqwest::Url>()
        .map(|url| url.to_string())
        .unwrap_or(declared)
}

#[cfg(test)]
mod referer_tests {
    use super::as_referer;

    #[test]
    fn supplies_the_empty_path_without_touching_a_real_one() {
        // The case that broke covers: bare origin gets its slash.
        assert_eq!(
            as_referer("https://www.manganato.gg".into()),
            "https://www.manganato.gg/"
        );
        // Already correct, and must not gain a second slash.
        assert_eq!(
            as_referer("https://www.manganato.gg/".into()),
            "https://www.manganato.gg/"
        );
        // A source that declares a path keeps exactly that path — appending a
        // slash here would break the referer for a site that checks it.
        assert_eq!(
            as_referer("https://www.webtoons.com/en".into()),
            "https://www.webtoons.com/en"
        );
        // Anything unparseable is passed through rather than dropped.
        assert_eq!(as_referer(String::new()), "");
    }
}

pub(crate) fn sniff_format(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some("png"),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Some("gif"),
        // RIFF and ftyp both carry a four byte length before the tag naming the
        // format, so the discriminator sits at offset 8 rather than 0.
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("webp"),
        [
            _,
            _,
            _,
            _,
            b'f',
            b't',
            b'y',
            b'p',
            b'a',
            b'v',
            b'i',
            b'f',
            ..,
        ] => Some("avif"),
        _ => None,
    }
}

fn pick_extension(url: &str, content_type: Option<&str>, bytes: &[u8]) -> String {
    const ALLOWED: [&str; 6] = ["jpg", "jpeg", "png", "webp", "gif", "avif"];

    if let Some(ext) = sniff_format(bytes) {
        return ext.to_owned();
    }

    let from_type = content_type
        .and_then(|v| v.split('/').nth(1))
        .map(|s| s.split(['+', ';']).next().unwrap_or(s).to_ascii_lowercase())
        .filter(|ext| ALLOWED.contains(&ext.as_str()));

    if let Some(ext) = from_type {
        return ext;
    }

    let from_url = url
        .rsplit('/')
        .next()
        .and_then(|name| name.rsplit_once('.'))
        .map(|(_, ext)| {
            ext.split(['?', '#'])
                .next()
                .unwrap_or(ext)
                .to_ascii_lowercase()
        })
        .filter(|ext| ALLOWED.contains(&ext.as_str()));

    from_url.unwrap_or_else(|| "jpg".to_owned())
}

#[cfg(test)]
mod extension_tests {
    use super::pick_extension;

    const JPEG: &[u8] = &[
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F', 0, 1,
    ];
    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    const WEBP: &[u8] = b"RIFF\x24\x00\x00\x00WEBPVP8 ";
    const GIF: &[u8] = b"GIF89a\x01\x00\x01\x00\x00\x00";

    #[test]
    fn the_bytes_beat_a_url_and_a_header_that_both_lie() {
        // The measured WeebCentral case: a `.png` URL served as `image/png`
        // carrying a JPEG. Neither claim can decide this, so the body does.
        assert_eq!(
            pick_extension("https://x.test/0003-001.png", Some("image/png"), JPEG),
            "jpg"
        );
    }

    #[test]
    fn each_signature_is_recognised() {
        let none = None;
        assert_eq!(pick_extension("https://x.test/a", none, PNG), "png");
        assert_eq!(pick_extension("https://x.test/a", none, WEBP), "webp");
        assert_eq!(pick_extension("https://x.test/a", none, GIF), "gif");
    }

    #[test]
    fn an_unrecognised_body_falls_back_to_the_served_type() {
        assert_eq!(
            pick_extension(
                "https://x.test/a.png",
                Some("image/avif"),
                b"\x00\x01\x02\x03"
            ),
            "avif"
        );
    }

    #[test]
    fn then_to_the_url_and_finally_to_jpg() {
        let none = None;
        assert_eq!(
            pick_extension("https://x.test/a.webp?token=1", none, b"\x00\x01\x02\x03"),
            "webp"
        );
        assert_eq!(
            pick_extension("https://x.test/image", Some("image/tiff"), b"\x00"),
            "jpg"
        );
    }

    #[test]
    fn a_body_too_short_to_have_a_signature_does_not_panic() {
        assert_eq!(pick_extension("https://x.test/a.png", None, b""), "png");
    }
}

#[allow(clippy::too_many_arguments)]
fn emit(
    app: &AppHandle,
    queue: &Queue,
    source_id: &str,
    manga_id: &str,
    manga_title: &str,
    chapter_id: &str,
    title: &str,
    state: DownloadState,
    done: u32,
    total: u32,
    error: Option<String>,
) {
    let progress = DownloadProgress {
        source_id: source_id.to_owned(),
        manga_id: manga_id.to_owned(),
        manga_title: manga_title.to_owned(),
        chapter_id: chapter_id.to_owned(),
        title: title.to_owned(),
        state,
        done,
        total,
        error,
    };

    {
        let key = (
            progress.source_id.clone(),
            progress.manga_id.clone(),
            progress.chapter_id.clone(),
        );
        let mut state = queue.lock().unwrap();
        let live = &mut state.live;

        match position(live, &key) {
            Some(index) if is_terminal(&progress.state) => {
                live.remove(index);
            }
            Some(index) => live[index] = progress.clone(),
            None if !is_terminal(&progress.state) => live.push(progress.clone()),
            None => {}
        }
    }

    let _ = tauri::Emitter::emit(app, DOWNLOAD_PROGRESS, &progress);
}

#[cfg(test)]
mod dispatch_tests {
    use super::*;

    fn flying(entries: &[(&str, usize)]) -> HashMap<String, usize> {
        entries
            .iter()
            .map(|(source, count)| ((*source).to_owned(), *count))
            .collect()
    }

    fn pick(pending: &[&str], in_flight: &[(&str, usize)], limit: usize) -> Option<usize> {
        pick_next(pending.iter().copied(), &flying(in_flight), limit)
    }

    #[test]
    fn nothing_pending_picks_nothing() {
        assert_eq!(pick(&[], &[], 2), None);
    }

    #[test]
    fn takes_the_head_while_a_slot_is_free() {
        assert_eq!(pick(&["a", "b"], &[], 2), Some(0));
        assert_eq!(pick(&["a", "b"], &[("a", 1)], 2), Some(0));
    }

    #[test]
    fn waits_once_the_limit_is_reached() {
        assert_eq!(pick(&["a"], &[("a", 1), ("b", 1)], 2), None);
        assert_eq!(pick(&["b"], &[("a", 1)], 1), None);
    }

    #[test]
    fn a_saturated_source_is_skipped_for_the_next_one() {
        assert_eq!(pick(&["a", "a", "b"], &[("a", 2)], 4), Some(2));
    }

    #[test]
    fn a_lone_source_never_exceeds_its_cap() {
        assert_eq!(pick(&["a", "a"], &[("a", MAX_PER_SOURCE)], 4), None);
        assert_eq!(pick(&["a", "a"], &[("a", MAX_PER_SOURCE - 1)], 4), Some(0));
    }

    #[test]
    fn keeps_fifo_order_among_sources_with_room() {
        assert_eq!(pick(&["b", "a", "b"], &[("a", 1)], 4), Some(0));
        assert_eq!(pick(&["a", "b"], &[("a", 2)], 4), Some(1));
    }

    #[test]
    fn nothing_is_picked_when_every_pending_source_is_saturated() {
        assert_eq!(pick(&["a", "b"], &[("a", 2), ("b", 2)], 4), None);
    }

    #[test]
    fn lowering_the_limit_below_the_in_flight_count_holds_dispatch() {
        assert_eq!(pick(&["c"], &[("a", 2), ("b", 1)], 2), None);
        assert_eq!(pick(&["c"], &[("a", 1)], 2), Some(0));
    }

    #[test]
    fn release_forgets_a_source_that_reaches_zero() {
        let mut per_source = flying(&[("a", 2), ("b", 1)]);

        release(&mut per_source, "a");
        assert_eq!(per_source.get("a"), Some(&1));

        release(&mut per_source, "b");
        assert!(!per_source.contains_key("b"));

        release(&mut per_source, "missing");
        assert_eq!(per_source.len(), 1);
    }
}

#[cfg(test)]
mod queue_tests {
    use super::*;
    use std::time::Duration;

    fn queue() -> Queue {
        Arc::new(Mutex::new(QueueState {
            live: Vec::new(),
            cancelled: HashSet::new(),
        }))
    }

    fn key() -> Key {
        ("src".into(), "manga".into(), "ch1".into())
    }

    fn progress() -> DownloadProgress {
        DownloadProgress {
            source_id: "src".into(),
            manga_id: "manga".into(),
            manga_title: "Manga".into(),
            chapter_id: "ch1".into(),
            title: "Chapter 1".into(),
            state: DownloadState::Queued,
            done: 0,
            total: 0,
            error: None,
        }
    }

    #[test]
    fn requeueing_a_cancelled_chapter_clears_its_mark() {
        let queue = queue();
        assert!(admit(&queue, &key(), &progress()));
        assert!(mark_cancelled(&queue, key()));

        // The worker dropped the live entry but the mark is still there, as it
        // would be with a retry landing mid-teardown.
        queue.lock().unwrap().live.clear();

        assert!(admit(&queue, &key(), &progress()));
        assert!(!is_cancelled(&queue, &key()));
        assert!(
            !admit(&queue, &key(), &progress()),
            "duplicate must be refused"
        );
    }

    #[tokio::test]
    async fn waiting_for_cancel_wakes_as_soon_as_it_lands() {
        let queue = queue();
        let notify = Arc::new(Notify::new());
        assert!(admit(&queue, &key(), &progress()));

        let waiter = {
            let (queue, notify) = (queue.clone(), notify.clone());
            tokio::spawn(async move { wait_until_cancelled(&queue, &notify, &key()).await })
        };

        tokio::task::yield_now().await;
        assert!(!waiter.is_finished());

        assert!(mark_cancelled(&queue, key()));
        notify.notify_waiters();

        tokio::time::timeout(Duration::from_secs(1), waiter)
            .await
            .expect("waiter did not wake")
            .unwrap();
    }

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let dir =
                std::env::temp_dir().join(format!("nomanga-swap-{}", random_suffix().unwrap()));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        fn names(&self) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(&self.0)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    fn paths(scratch: &Scratch) -> (PathBuf, PathBuf, PathBuf) {
        (
            scratch.0.join(".part-ch1-x"),
            scratch.0.join("ch1"),
            scratch.0.join(".old-ch1-x"),
        )
    }

    fn seed_existing(chapter_dir: &Path) {
        std::fs::create_dir_all(chapter_dir).unwrap();
        std::fs::write(chapter_dir.join("0001.jpg"), b"old").unwrap();
    }

    #[tokio::test]
    async fn a_missing_staging_dir_leaves_the_old_copy_in_place() {
        let scratch = Scratch::new();
        let (staging, chapter_dir, backup) = paths(&scratch);
        seed_existing(&chapter_dir);

        let result = swap_into_place(&staging, &chapter_dir, &backup, || async { Ok(()) }).await;

        assert!(result.is_err());
        assert_eq!(std::fs::read(chapter_dir.join("0001.jpg")).unwrap(), b"old");
        assert_eq!(scratch.names(), vec!["ch1"]);
    }

    #[tokio::test]
    async fn a_failed_record_rolls_back_to_the_old_copy() {
        let scratch = Scratch::new();
        let (staging, chapter_dir, backup) = paths(&scratch);
        seed_existing(&chapter_dir);
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(staging.join("0001.png"), b"new").unwrap();

        let result = swap_into_place(&staging, &chapter_dir, &backup, || async {
            Err("db down".to_owned())
        })
        .await;

        assert_eq!(result, Err("db down".to_owned()));
        assert_eq!(std::fs::read(chapter_dir.join("0001.jpg")).unwrap(), b"old");
        assert!(!chapter_dir.join("0001.png").exists());
        assert_eq!(scratch.names(), vec!["ch1"]);
    }

    #[tokio::test]
    async fn a_successful_swap_replaces_the_old_copy() {
        let scratch = Scratch::new();
        let (staging, chapter_dir, backup) = paths(&scratch);
        seed_existing(&chapter_dir);
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(staging.join("0001.png"), b"new").unwrap();

        swap_into_place(&staging, &chapter_dir, &backup, || async { Ok(()) })
            .await
            .unwrap();

        assert_eq!(std::fs::read(chapter_dir.join("0001.png")).unwrap(), b"new");
        assert!(!chapter_dir.join("0001.jpg").exists());
        assert_eq!(scratch.names(), vec!["ch1"]);
    }
}
