use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_dto::history::{ContinueReadingItem, HistoryEntryRef, ReadProgress};
use serde_json::json;
use std::collections::HashSet;

use crate::services::ipc;

#[derive(Clone, Copy)]
pub struct History {
    pub resuming: RwSignal<Option<Vec<ContinueReadingItem>>>,
    pub error: RwSignal<Option<String>>,
    pub removing: RwSignal<bool>,
    /// The largest page any screen has asked for. Home wants 15 and History
    /// 100 from the same list, and whichever answers last would otherwise
    /// decide how much of it the other one sees.
    loaded_limit: StoredValue<i32>,
    /// Bumped per fetch, so an older answer landing late is dropped.
    seq: StoredValue<u64>,
}

impl History {
    pub fn provide() -> Self {
        let history = Self {
            resuming: RwSignal::new(None),
            error: RwSignal::new(None),
            removing: RwSignal::new(false),
            loaded_limit: StoredValue::new(0),
            seq: StoredValue::new(0),
        };

        provide_context(history);
        history
    }

    pub fn expect() -> Self {
        expect_context::<Self>()
    }

    pub fn ensure_loaded(&self, limit: i32) {
        if self.resuming.get_untracked().is_none() || self.loaded_limit.get_value() < limit {
            self.refresh(limit);
        }
    }

    pub fn refresh(&self, limit: i32) {
        let history = *self;
        let limit = limit.max(history.loaded_limit.try_get_value().unwrap_or(0));

        let Some(seq) = history.seq.try_update_value(|seq| {
            *seq += 1;
            *seq
        }) else {
            return;
        };

        spawn_local(async move {
            let args = json!({ "limit": limit });
            let result = ipc::call::<Vec<ContinueReadingItem>>("continue_reading", args).await;

            if history.seq.try_get_value() != Some(seq) {
                return;
            }

            match result {
                Ok(items) => {
                    history.loaded_limit.try_set_value(limit);
                    history.resuming.try_set(Some(items));
                }
                Err(err) => {
                    history.error.try_set(Some(err));
                }
            }
        });
    }

    /// Dropped from the list as soon as the call succeeds, then reconciled with
    /// a refetch -- the removal is what the user sees either way, and the
    /// refetch is what fills the gap it leaves at the bottom of the page.
    pub fn remove_entries(&self, entries: Vec<HistoryEntryRef>, on_done: Option<Callback<()>>) {
        if entries.is_empty() {
            if let Some(on_done) = on_done {
                on_done.try_run(());
            }
            return;
        }

        let history = *self;
        history.removing.try_set(true);

        spawn_local(async move {
            let gone: HashSet<(String, String)> = entries
                .iter()
                .map(|entry| (entry.source_id.clone(), entry.manga_id.clone()))
                .collect();

            let args = json!({ "entries": entries });

            match ipc::call_unit("remove_history_entries", args).await {
                Ok(()) => {
                    history.resuming.try_update(|items| {
                        if let Some(items) = items.as_mut() {
                            items.retain(|item| {
                                !gone.contains(&(item.source_id.clone(), item.manga_id.clone()))
                            });
                        }
                    });
                }
                Err(err) => {
                    history.error.try_set(Some(err));
                }
            }

            history.removing.try_set(false);

            if let Some(limit) = history.loaded_limit.try_get_value() {
                history.refresh(limit);
            }

            if let Some(on_done) = on_done {
                on_done.try_run(());
            }
        });
    }
}

/// Read state for one series. Page-scoped rather than a context store: nothing
/// outside the manga page it belongs to reads it, and it dies with the route.
#[derive(Clone, Copy)]
pub struct MangaHistory {
    entry: StoredValue<(String, String)>,
    pub read: RwSignal<Option<HashSet<String>>>,
    pub progress: RwSignal<Option<Option<ReadProgress>>>,
    pub error: RwSignal<Option<String>>,
}

impl MangaHistory {
    pub fn load(source_id: String, manga_id: String) -> Self {
        let history = Self {
            entry: StoredValue::new((source_id, manga_id)),
            read: RwSignal::new(None),
            progress: RwSignal::new(None),
            error: RwSignal::new(None),
        };

        history.refresh();
        history
    }

    /// Also called from `mark` after an await, when the page may be gone; a
    /// disposed entry means there is no one left to refresh for.
    pub fn refresh(&self) {
        let history = *self;
        let Some((source_id, manga_id)) = history.entry.try_get_value() else {
            return;
        };

        {
            let (source_id, manga_id) = (source_id.clone(), manga_id.clone());
            spawn_local(async move {
                let args = json!({ "sourceId": source_id, "mangaId": manga_id });
                match ipc::call::<Vec<String>>("read_chapters_for_manga", args).await {
                    Ok(ids) => {
                        history.read.try_set(Some(ids.into_iter().collect()));
                    }
                    Err(err) => {
                        history.error.try_set(Some(err));
                    }
                }
            });
        }

        spawn_local(async move {
            let args = json!({ "sourceId": source_id, "mangaId": manga_id });
            match ipc::call::<Option<ReadProgress>>("get_progress", args).await {
                Ok(progress) => {
                    history.progress.try_set(Some(progress));
                }
                Err(err) => {
                    history.error.try_set(Some(err));
                }
            }
        });
    }

    pub fn is_read(&self, chapter_id: &str) -> bool {
        self.read
            .with(|read| read.as_ref().is_some_and(|set| set.contains(chapter_id)))
    }

    pub fn resume_chapter_id(&self) -> Option<String> {
        self.progress
            .get()
            .flatten()
            .map(|progress| progress.last_chapter_id)
    }

    /// The page it left off on, or `None` once the chapter is finished — a
    /// completed chapter has no page worth returning to.
    pub fn resume_page(&self) -> Option<i32> {
        self.progress
            .get()
            .flatten()
            .filter(|progress| !progress.last_chapter_done)
            .map(|progress| progress.last_page)
    }

    /// Written locally before the call so the table reacts on the click, then
    /// reconciled against what the database actually stored.
    pub fn mark(&self, chapter_ids: Vec<String>, read: bool) {
        if chapter_ids.is_empty() {
            return;
        }

        let history = *self;

        history.read.update(|current| {
            if let Some(set) = current.as_mut() {
                for id in &chapter_ids {
                    if read {
                        set.insert(id.clone());
                    } else {
                        set.remove(id);
                    }
                }
            }
        });

        let (source_id, manga_id) = history.entry.get_value();
        spawn_local(async move {
            let args = json!({
                "sourceId": source_id,
                "mangaId": manga_id,
                "chapterIds": chapter_ids,
            });

            let cmd = if read {
                "mark_chapters_read"
            } else {
                "mark_chapters_unread"
            };

            if let Err(err) = ipc::call_unit(cmd, args).await {
                history.error.try_set(Some(err));
            }

            history.refresh();
        });
    }
}

pub async fn update_progress(
    source_id: &str,
    manga_id: &str,
    chapter_id: &str,
    page: i32,
    chapter_done: bool,
) -> Result<(), String> {
    let args = json!({
        "sourceId": source_id,
        "mangaId": manga_id,
        "chapterId": chapter_id,
        "page": page,
        "chapterDone": chapter_done,
    });

    ipc::call_unit("update_progress", args).await
}

pub async fn finish_chapter(
    source_id: &str,
    manga_id: &str,
    chapter_id: &str,
    last_page: i32,
) -> Result<(), String> {
    let args = json!({
        "sourceId": source_id,
        "mangaId": manga_id,
        "chapterId": chapter_id,
        "lastPage": last_page,
    });

    ipc::call_unit("finish_chapter", args).await
}

pub async fn get_progress(source_id: &str, manga_id: &str) -> Result<Option<ReadProgress>, String> {
    let args = json!({ "sourceId": source_id, "mangaId": manga_id });
    ipc::call("get_progress", args).await
}
