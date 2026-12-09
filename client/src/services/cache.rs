use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_dto::cache::ImageCacheStats;
use serde_json::json;

use crate::services::ipc;

#[derive(Clone, Copy)]
pub struct ImageCache {
    pub stats: RwSignal<Option<ImageCacheStats>>,
    pub clearing: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
}

impl ImageCache {
    pub fn provide() -> Self {
        let cache = Self {
            stats: RwSignal::new(None),
            clearing: RwSignal::new(false),
            error: RwSignal::new(None),
        };

        provide_context(cache);
        cache
    }

    pub fn expect() -> Self {
        expect_context::<Self>()
    }

    pub fn ensure_loaded(&self) {
        if self.stats.get_untracked().is_none() {
            self.refresh();
        }
    }

    pub fn refresh(&self) {
        let cache = *self;
        spawn_local(async move {
            match ipc::call::<ImageCacheStats>("image_cache_stats", json!({})).await {
                Ok(stats) => cache.stats.set(Some(stats)),
                Err(err) => cache.error.set(Some(err)),
            }
        });
    }

    pub fn clear(&self) {
        if self.clearing.get_untracked() {
            return;
        }

        let cache = *self;
        cache.clearing.set(true);

        spawn_local(async move {
            if let Err(err) = ipc::call_unit("clear_image_cache", json!({})).await {
                cache.error.set(Some(err));
            }

            cache.clearing.set(false);
            cache.refresh();
        });
    }
}

pub fn format_bytes(bytes: f64) -> String {
    if bytes < 1024.0 {
        return format!("{} B", bytes.round());
    }

    let units = ["KB", "MB", "GB"];
    let mut value = bytes / 1024.0;
    let mut unit = 0;

    while value >= 1024.0 && unit < units.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }

    let decimals = if value >= 10.0 { 0 } else { 1 };
    format!("{value:.decimals$} {}", units[unit])
}
