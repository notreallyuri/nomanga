use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CategorySort {
    Added,
    Title,
    Unread,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub sort_order: i32,
    pub hidden: bool,
    pub locked: bool,
    pub is_default: bool,
    pub skip_updates: bool,
    pub sort_mode: CategorySort,
    pub color: Option<String>,
    pub icon: Option<String>,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryOptions {
    pub hidden: bool,
    pub locked: bool,
    pub is_default: bool,
    pub skip_updates: bool,
    pub sort_mode: CategorySort,
    pub color: Option<String>,
    pub icon: Option<String>,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryCount {
    pub category_id: String,
    pub count: i32,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryItem {
    pub source_id: String,
    pub manga_id: String,
    pub title: String,
    pub cover_url: String,
    pub added_at: DateTime<Utc>,
    pub cached_total_chapters: i32,
    pub read_chapters: i32,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryRef {
    pub source_id: String,
    pub manga_id: String,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type")]
pub enum CategoryFilter {
    #[default]
    All,
    Uncategorized,
    Category {
        id: String,
    },
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LibrarySearchField {
    Title,
    Author,
    Artist,
    Tag,
    Description,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LibrarySearch {
    pub field: LibrarySearchField,
    pub query: String,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum RefreshScope {
    All,
    Category { id: String },
    Entries { entries: Vec<EntryRef> },
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryUpdate {
    pub source_id: String,
    pub manga_id: String,
    pub title: String,
    pub cover_url: String,
    pub new_count: i32,
    pub latest_chapter_id: String,
    pub latest_chapter_title: String,
    pub latest_number: f64,
    pub found_at: DateTime<Utc>,
    #[serde(default)]
    pub chapters: Vec<UpdateChapter>,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateChapter {
    pub chapter_id: String,
    pub title: String,
    pub number: f64,
    pub found_at: DateTime<Utc>,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshSummary {
    pub checked: u32,
    pub new_chapters: u32,
    pub cancelled: bool,
    /// Entries the run could not check. Defaulted so an older client reading a
    /// newer summary still parses.
    #[serde(default)]
    pub failed: Vec<RefreshFailure>,
}

/// One entry a refresh run could not check, and what the source said. Carries
/// the source id rather than its name: the frontend already holds the source
/// list, and a name copied in here would go stale against it.
#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefreshFailure {
    pub source_id: String,
    pub manga_id: String,
    pub title: String,
    pub error: String,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryRefreshProgress {
    pub done: u32,
    pub total: u32,
    pub current_title: String,
}
