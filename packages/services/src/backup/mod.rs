use crate::settings::Settings;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

mod export;
mod file;
mod import;
pub mod rows;

#[cfg(test)]
mod test;

pub use export::export;
pub use file::{read_file, write_file};
pub use import::import;
pub use nomanga_dto::backup::{ExtensionRef, ImportMode, ImportReport};
use rows::{
    CategoryRow, EntryCategoryRow, LibraryEntryRow, MangaRow, ProgressRow, ReadChapterRow,
    ReaderOverrideRow, RepositoryRow, SourcePreferenceRow, SourceSettingRow,
};

pub const VERSION: u32 = 1;

#[derive(Clone, Serialize, Deserialize)]
pub struct Backup {
    pub version: u32,
    pub created_at: DateTime<Utc>,
    pub app_version: String,
    pub settings: Settings,
    pub extensions: Vec<ExtensionRef>,
    pub manga: Vec<MangaRow>,
    pub library: Vec<LibraryEntryRow>,
    pub categories: Vec<CategoryRow>,
    pub entry_categories: Vec<EntryCategoryRow>,
    pub read_chapters: Vec<ReadChapterRow>,
    pub progress: Vec<ProgressRow>,
    pub source_preferences: Vec<SourcePreferenceRow>,
    pub source_settings: Vec<SourceSettingRow>,
    pub reader_overrides: Vec<ReaderOverrideRow>,
    // Added after VERSION 1 shipped; defaulting keeps older backups readable
    // rather than forcing a version bump for an additive field.
    #[serde(default)]
    pub repositories: Vec<RepositoryRow>,
}
