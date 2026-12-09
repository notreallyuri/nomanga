use serde::{Deserialize, Serialize};
use crate::cache::ImageCacheStats;
use crate::settings::Settings;

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableCount {
    pub name: String,
    pub rows: f64,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TablePage {
    pub name: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
    pub total: f64,
    pub page: u32,
    pub page_size: u32,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebugPath {
    pub name: String,
    pub path: String,
    pub exists: bool,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebugExtension {
    pub id: String,
    pub version: String,
    pub abi_version: u32,
    pub sources: Vec<String>,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Clone, Serialize, Deserialize)]
pub struct DebugState {
    pub app_version: String,
    pub abi_version: u32,
    pub device_name: String,
    pub paths: Vec<DebugPath>,
    pub extensions: Vec<DebugExtension>,
    pub image_cache: ImageCacheStats,
    pub tables: Vec<TableCount>,
    pub settings: Settings,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Clone, Serialize, Deserialize)]
pub struct CallEntry {
    pub source_id: String,
    pub method: String,
    pub url: String,
    pub status: Option<u16>,
    pub error: Option<String>,
    pub duration_ms: f64,
    pub at: String,
    pub request_headers: Vec<(String, String)>,
    pub response_headers: Vec<(String, String)>,
    pub body: String,
    pub body_bytes: f64,
    pub truncated: bool,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Clone, Serialize, Deserialize)]
pub struct CallLogState {
    pub recording: bool,
    pub entries: Vec<CallEntry>,
}
