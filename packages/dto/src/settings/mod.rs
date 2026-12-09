use serde::{Deserialize, Serialize};

pub mod appearance;
pub mod browse;
pub mod reader;
pub mod sidebar;
pub mod system;

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub appearance: appearance::AppearanceSettings,
    pub browse: browse::BrowseSettings,
    pub reader: reader::ReaderSettings,
    pub sidebar: sidebar::SidebarSettings,
    pub system: system::SystemSettings,
}
