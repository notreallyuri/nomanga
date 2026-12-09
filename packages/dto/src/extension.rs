use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use crate::source::SourcePreference;
use nomanga_core::extension::config::Setting;
use nomanga_core::extension::info::ExtensionInfo;
use nomanga_core::extension::repository::RepositoryIndex;
use nomanga_core::extension::source::SourceInfo;
use std::collections::HashMap;

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Repository {
    pub url: String,
    pub name: String,
    pub added_at: DateTime<Utc>,
    pub last_fetched_at: Option<DateTime<Utc>>,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledExtension {
    pub info: ExtensionInfo,
    pub sources: Vec<SourceInfo>,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceSettings {
    pub schema: Vec<Setting>,
    pub values: HashMap<String, String>,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceWithPreference {
    pub info: SourceInfo,
    pub preference: SourcePreference,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryCatalog {
    pub repository: Repository,
    pub index: Option<RepositoryIndex>,
    pub error: Option<String>,
    pub unsupported: Vec<String>,
}
