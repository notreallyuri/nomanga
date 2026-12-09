use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_dto::downloads::DownloadedManga;
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;

use crate::services::ipc;

/// Mirrors the queue types in the Tauri crate. They live beside the queue
/// itself rather than in `nomanga-dto`, so the wasm side restates them instead
/// of importing them.
#[derive(Clone, Copy, PartialEq, Debug, Deserialize)]
pub enum DownloadState {
    Queued,
    Downloading,
    Done,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Deserialize)]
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

impl DownloadProgress {
    pub fn active(&self) -> bool {
        matches!(
            self.state,
            DownloadState::Queued | DownloadState::Downloading
        )
    }

    pub fn label(&self) -> String {
        match self.state {
            DownloadState::Queued => "Queued".to_owned(),
            DownloadState::Downloading => format!("Downloading {}/{}", self.done, self.total),
            DownloadState::Done => "Downloaded".to_owned(),
            DownloadState::Cancelled => "Cancelled".to_owned(),
            DownloadState::Failed => self
                .error
                .clone()
                .unwrap_or_else(|| "Download failed \u{2014} retry".to_owned()),
        }
    }
}

pub struct DownloadTarget {
    pub chapter_id: String,
    pub title: String,
}

fn key(source_id: &str, manga_id: &str, chapter_id: &str) -> String {
    format!("{source_id}/{manga_id}/{chapter_id}")
}

#[derive(Clone, Copy)]
pub struct Downloads {
    pub items: RwSignal<Option<Vec<DownloadedManga>>>,
    /// Live queue state keyed by source/manga/chapter. Terminal states are kept
    /// rather than dropped: a failed chapter has to stay visible as failed, and
    /// a finished one is what tells the row to re-check the on-disk list.
    pub live: RwSignal<HashMap<String, DownloadProgress>>,
    pub paused: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
}

impl Downloads {
    pub fn provide() -> Self {
        let downloads = Self {
            items: RwSignal::new(None),
            live: RwSignal::new(HashMap::new()),
            paused: RwSignal::new(false),
            error: RwSignal::new(None),
        };

        downloads.watch_progress();
        downloads.load_queue();
        downloads.load_paused();

        provide_context(downloads);
        downloads
    }

    pub fn expect() -> Self {
        expect_context::<Self>()
    }

    pub fn ensure_loaded(&self) {
        if self.items.get_untracked().is_none() {
            self.refresh();
        }
    }

    pub fn refresh(&self) {
        let downloads = *self;
        spawn_local(async move {
            match ipc::call::<Vec<DownloadedManga>>("list_downloads", json!({})).await {
                Ok(items) => downloads.items.set(Some(items)),
                Err(err) => downloads.error.set(Some(err)),
            }
        });
    }

    /// Queue progress arrives whether this screen started the batch or a
    /// restored one did, so the subscription is for the life of the page.
    fn watch_progress(&self) {
        let downloads = *self;
        ipc::listen("download-progress", move |payload| {
            let Ok(progress) = serde_json::from_value::<DownloadProgress>(payload) else {
                return;
            };

            let id = key(
                &progress.source_id,
                &progress.manga_id,
                &progress.chapter_id,
            );
            let finished = progress.state == DownloadState::Done;

            downloads.live.update(|live| {
                live.insert(id, progress);
            });

            // The chapter is on disk now, so anything listing what is downloaded
            // is a row out of date.
            if finished {
                downloads.refresh();
            }
        });
    }

    /// Progress events are sent once and never replayed, so a frontend that
    /// reloaded mid-queue would only learn about a chapter when its turn came --
    /// and a paused queue would look empty. The snapshot fills in the rest.
    pub fn load_queue(&self) {
        let downloads = *self;
        spawn_local(async move {
            let Ok(queued) = ipc::call::<Vec<DownloadProgress>>("download_queue", json!({})).await
            else {
                return;
            };

            downloads.live.update(|live| {
                for item in queued {
                    let id = key(&item.source_id, &item.manga_id, &item.chapter_id);

                    // A live event only ever moves an entry forward, so a
                    // snapshot that lands late must not roll one back.
                    live.entry(id).or_insert(item);
                }
            });
        });
    }

    fn load_paused(&self) {
        let downloads = *self;
        spawn_local(async move {
            if let Ok(paused) = ipc::call::<bool>("downloads_paused", json!({})).await {
                downloads.paused.set(paused);
            }
        });
    }

    pub fn queued(&self) -> Signal<Vec<DownloadProgress>> {
        let live = self.live;

        Signal::derive(move || {
            let mut items = live.with(|live| live.values().cloned().collect::<Vec<_>>());

            // What is moving first, then what is waiting, then what is done with
            // -- the order the dialog reads top to bottom.
            items.sort_by_key(|item| match item.state {
                DownloadState::Downloading => 0,
                DownloadState::Queued => 1,
                DownloadState::Failed => 2,
                DownloadState::Done => 3,
                DownloadState::Cancelled => 4,
            });

            items
        })
    }

    pub fn active_count(&self) -> Signal<usize> {
        let live = self.live;

        Signal::derive(move || live.with(|live| live.values().filter(|i| i.active()).count()))
    }

    /// The one the sidebar draws a bar for. A chapter's page list is fetched
    /// before its first `Downloading` event and that fetch is rate limited, so
    /// between chapters nothing is downloading; falling back to the next queued
    /// one keeps the bar on screen instead of blinking out for seconds.
    pub fn current(&self) -> Signal<Option<DownloadProgress>> {
        let live = self.live;

        Signal::derive(move || {
            live.with(|live| {
                let pick = |state: DownloadState| {
                    live.iter()
                        .filter(|(_, item)| item.state == state)
                        .min_by(|a, b| a.0.cmp(b.0))
                        .map(|(_, item)| item.clone())
                };

                pick(DownloadState::Downloading).or_else(|| pick(DownloadState::Queued))
            })
        })
    }

    pub fn set_paused(&self, paused: bool) {
        let downloads = *self;
        downloads.paused.set(paused);

        spawn_local(async move {
            let args = json!({ "paused": paused });

            if let Err(err) = ipc::call_unit("set_downloads_paused", args).await {
                downloads.paused.set(!paused);
                downloads.error.set(Some(err));
            }
        });
    }

    pub fn cancel(&self, source_id: String, manga_id: String, chapter_id: String) {
        let downloads = *self;
        spawn_local(async move {
            let args = json!({
                "sourceId": source_id,
                "mangaId": manga_id,
                "chapterId": chapter_id,
            });

            if let Err(err) = ipc::call_unit("cancel_download", args).await {
                downloads.error.set(Some(err));
            }
        });
    }

    pub fn cancel_all(&self) {
        let downloads = *self;
        spawn_local(async move {
            if let Err(err) = ipc::call_unit("cancel_all_downloads", json!({})).await {
                downloads.error.set(Some(err));
            }
        });
    }

    /// Terminal rows only. Anything still queued or downloading has to stay, or
    /// the queue would look empty while it is still running.
    pub fn clear_finished(&self) {
        self.live
            .update(|live| live.retain(|_, item| item.active()));
    }

    pub fn progress_for(
        &self,
        source_id: &str,
        manga_id: &str,
        chapter_id: &str,
    ) -> Option<DownloadProgress> {
        let id = key(source_id, manga_id, chapter_id);
        self.live.with(|live| live.get(&id).cloned())
    }

    pub fn queue(
        &self,
        source_id: String,
        manga_id: String,
        manga_title: String,
        targets: Vec<DownloadTarget>,
    ) {
        if targets.is_empty() {
            return;
        }

        let downloads = *self;

        // `chapter_id`, not `chapterId`: Tauri camel-cases a command's own
        // arguments, but the fields inside one are deserialized by serde, which
        // was never told to rename anything.
        let targets = targets
            .into_iter()
            .map(|target| json!({ "chapter_id": target.chapter_id, "title": target.title }))
            .collect::<Vec<_>>();

        spawn_local(async move {
            let args = json!({
                "sourceId": source_id,
                "mangaId": manga_id,
                "mangaTitle": manga_title,
                "targets": targets,
            });

            if let Err(err) = ipc::call_unit("queue_downloads", args).await {
                downloads.error.set(Some(err));
            }
        });
    }

    pub fn delete(&self, source_id: String, manga_id: String, chapter_ids: Vec<String>) {
        let downloads = *self;
        spawn_local(async move {
            for chapter_id in chapter_ids {
                let args = json!({
                    "sourceId": source_id,
                    "mangaId": manga_id,
                    "chapterId": chapter_id,
                });

                if let Err(err) = ipc::call_unit("delete_download", args).await {
                    downloads.error.set(Some(err));
                    break;
                }

                // A `Done` left over from earlier in the session would otherwise
                // outlive the files it stood for.
                let id = key(&source_id, &manga_id, &chapter_id);
                downloads.live.try_update(|live| {
                    live.remove(&id);
                });
            }

            downloads.refresh();
        });
    }
}

/// Which chapters of one series are already on disk. Fetched per page rather
/// than derived from `Downloads::items`, which is the whole library's worth.
pub async fn downloaded_chapter_ids(
    source_id: &str,
    manga_id: &str,
) -> Result<Vec<String>, String> {
    let args = json!({ "sourceId": source_id, "mangaId": manga_id });
    ipc::call("downloaded_chapter_ids", args).await
}
