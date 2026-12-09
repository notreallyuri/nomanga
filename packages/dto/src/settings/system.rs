use serde::{Deserialize, Serialize};
use std::time::Duration;

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateInterval {
    #[default]
    Off,
    Every6Hours,
    Every12Hours,
    Every24Hours,
}

impl UpdateInterval {
    pub fn duration(self) -> Option<Duration> {
        let hours = match self {
            UpdateInterval::Off => return None,
            UpdateInterval::Every6Hours => 6,
            UpdateInterval::Every12Hours => 12,
            UpdateInterval::Every24Hours => 24,
        };
        Some(Duration::from_secs(hours * 60 * 60))
    }
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImageCacheLimit {
    Off,
    Mb256,
    #[default]
    Mb512,
    Gb1,
    Gb2,
}

impl ImageCacheLimit {
    pub fn bytes(self) -> Option<u64> {
        let megabytes = match self {
            ImageCacheLimit::Off => return None,
            ImageCacheLimit::Mb256 => 256,
            ImageCacheLimit::Mb512 => 512,
            ImageCacheLimit::Gb1 => 1024,
            ImageCacheLimit::Gb2 => 2048,
        };
        Some(megabytes * 1024 * 1024)
    }
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CategoryLockSession {
    #[default]
    UntilAppCloses,
    UntilLeave,
    IdleTimeout,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemSettings {
    pub update_on_startup: bool,
    pub background_updates: UpdateInterval,
    pub check_library_on_start: bool,
    pub confirm_removal: bool,
    pub enable_notifications: bool,
    pub image_cache_limit: ImageCacheLimit,
    pub category_lock_session: CategoryLockSession,
    pub category_lock_idle_minutes: u32,
    pub developer_mode: bool,
    pub experimental_cloudflare_bypass: bool,
    pub concurrent_downloads: u32,
}

pub const MIN_CONCURRENT_DOWNLOADS: u32 = 1;
pub const MAX_CONCURRENT_DOWNLOADS: u32 = 4;
pub const DEFAULT_CONCURRENT_DOWNLOADS: u32 = 2;

impl SystemSettings {
    pub fn sanitize(&mut self) {
        self.concurrent_downloads = self
            .concurrent_downloads
            .clamp(MIN_CONCURRENT_DOWNLOADS, MAX_CONCURRENT_DOWNLOADS);
    }
}

impl Default for SystemSettings {
    fn default() -> Self {
        Self {
            update_on_startup: true,
            background_updates: UpdateInterval::Off,
            // Defaults to on because it is what the app already did
            // unconditionally, so an existing settings file keeps its behaviour.
            check_library_on_start: true,
            confirm_removal: true,
            enable_notifications: true,
            image_cache_limit: ImageCacheLimit::default(),
            category_lock_session: CategoryLockSession::default(),
            category_lock_idle_minutes: 5,
            developer_mode: false,
            experimental_cloudflare_bypass: false,
            concurrent_downloads: DEFAULT_CONCURRENT_DOWNLOADS,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_settings_file_without_the_field_gets_the_default() {
        let settings: SystemSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.concurrent_downloads, DEFAULT_CONCURRENT_DOWNLOADS);
    }

    #[test]
    fn sanitize_pulls_the_limit_into_range() {
        for (given, expected) in [
            (0, MIN_CONCURRENT_DOWNLOADS),
            (99, MAX_CONCURRENT_DOWNLOADS),
            (3, 3),
        ] {
            let mut settings = SystemSettings {
                concurrent_downloads: given,
                ..SystemSettings::default()
            };
            settings.sanitize();
            assert_eq!(settings.concurrent_downloads, expected);
        }
    }
}
