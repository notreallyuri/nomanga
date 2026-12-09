use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct DownloadedChapter {
    pub source_id: String,
    pub manga_id: String,
    pub chapter_id: String,
    pub title: String,
    pub page_count: u32,
    pub total_bytes: f64,
    pub downloaded_at: String,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct DownloadedManga {
    pub source_id: String,
    pub manga_id: String,
    pub title: String,
    pub cover_url: String,
    pub total_bytes: f64,
    pub chapters: Vec<DownloadedChapter>,
}
