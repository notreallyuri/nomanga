use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourcePreference {
    pub source_id: String,
    pub enabled: bool,
    pub private: bool,
    pub blur_covers: bool,
    pub skip_updates: bool,
    pub hide_from_search: bool,
    pub default_category_id: Option<String>,
}

impl SourcePreference {
    pub fn default_for(source_id: &str) -> Self {
        Self {
            source_id: source_id.to_owned(),
            enabled: false,
            private: false,
            blur_covers: false,
            skip_updates: false,
            hide_from_search: false,
            default_category_id: None,
        }
    }
}
