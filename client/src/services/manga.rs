use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_core::data::chapter::Chapter;
use nomanga_core::data::manga::{Manga, Status};
use serde_json::json;

use crate::services::ipc;

pub fn status_label(status: &Status) -> &'static str {
    match status {
        Status::Ongoing => "Ongoing",
        Status::Completed => "Completed",
        Status::Hiatus => "Hiatus",
        Status::Cancelled => "Cancelled",
        Status::Unknown => "Unknown",
    }
}

/// One series' details and chapter list. Both legs are fetched independently so
/// the page can draw the cover and blurb while the chapter list is still in
/// flight -- chapters are the slower of the two on most sources.
#[derive(Clone, Copy)]
pub struct MangaDetails {
    entry: StoredValue<(String, String)>,
    pub manga: RwSignal<Option<Manga>>,
    pub chapters: RwSignal<Option<Vec<Chapter>>>,
    pub manga_error: RwSignal<Option<String>>,
    pub chapters_error: RwSignal<Option<String>>,
}

impl MangaDetails {
    pub fn load(source_id: String, manga_id: String) -> Self {
        let details = Self {
            entry: StoredValue::new((source_id, manga_id)),
            manga: RwSignal::new(None),
            chapters: RwSignal::new(None),
            manga_error: RwSignal::new(None),
            chapters_error: RwSignal::new(None),
        };

        details.refresh();
        details
    }

    pub fn refresh(&self) {
        let details = *self;
        let (source_id, manga_id) = details.entry.get_value();

        spawn_local(async move {
            let args = json!({ "sourceId": source_id, "mangaId": manga_id });
            match ipc::call::<Manga>("source_manga", args).await {
                Ok(manga) => details.manga.set(Some(manga)),
                Err(err) => details.manga_error.set(Some(err)),
            }
        });

        let (source_id, manga_id) = details.entry.get_value();
        spawn_local(async move {
            let args = json!({ "sourceId": source_id, "mangaId": manga_id });
            match ipc::call::<Vec<Chapter>>("source_chapters", args).await {
                Ok(chapters) => details.chapters.set(Some(chapters)),
                Err(err) => details.chapters_error.set(Some(err)),
            }
        });
    }
}

pub async fn is_in_library(source_id: &str, manga_id: &str) -> Result<bool, String> {
    let args = json!({ "sourceId": source_id, "mangaId": manga_id });
    ipc::call("is_in_library", args).await
}

pub async fn add_manga_to_library(
    source_id: &str,
    manga: &Manga,
    total_chapters: Option<i32>,
) -> Result<(), String> {
    let args = json!({
        "sourceId": source_id,
        "manga": manga,
        "totalChapters": total_chapters,
    });

    ipc::call_unit("add_manga_to_library", args).await
}
