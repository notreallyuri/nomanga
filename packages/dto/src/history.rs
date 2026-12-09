use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadProgress {
    pub source_id: String,
    pub manga_id: String,
    pub last_chapter_id: String,
    pub last_page: i32,
    pub last_chapter_done: bool,
    pub updated_at: DateTime<Utc>,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContinueReadingItem {
    pub source_id: String,
    pub manga_id: String,
    pub title: String,
    pub cover_url: String,
    pub last_chapter_id: String,
    pub last_chapter_title: Option<String>,
    pub last_page: i32,
    pub last_chapter_done: bool,
    pub updated_at: DateTime<Utc>,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntryRef {
    pub source_id: String,
    pub manga_id: String,
}
