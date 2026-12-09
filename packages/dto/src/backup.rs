use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImportMode {
    Merge,
    Replace,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportReport {
    pub entries: u32,
    pub categories: u32,
    pub read_chapters: u32,
    pub progress: u32,
    pub missing_extensions: Vec<ExtensionRef>,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionRef {
    pub id: String,
    pub version: String,
}
