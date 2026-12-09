use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_dto::extension::{InstalledExtension, SourceSettings, SourceWithPreference};
use nomanga_dto::library::Category;
use nomanga_dto::source::SourcePreference;
use serde_json::json;
use std::collections::BTreeMap;

use crate::services::browse::BrowseCache;
use crate::services::ipc;

#[derive(Clone, Copy)]
pub struct Sources {
    pub rows: RwSignal<Option<Vec<SourceWithPreference>>>,
    pub extensions: RwSignal<Option<Vec<InstalledExtension>>>,
    pub categories: RwSignal<Option<Vec<Category>>>,
    pub refreshing_filters: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    pub notice: RwSignal<Option<String>>,
}

impl Sources {
    pub fn provide() -> Self {
        let sources = Self {
            rows: RwSignal::new(None),
            extensions: RwSignal::new(None),
            categories: RwSignal::new(None),
            refreshing_filters: RwSignal::new(false),
            error: RwSignal::new(None),
            notice: RwSignal::new(None),
        };

        provide_context(sources);
        sources
    }

    pub fn expect() -> Self {
        expect_context::<Self>()
    }

    pub fn ensure_loaded(&self) {
        if self.rows.get_untracked().is_none() {
            self.refresh();
        }
    }

    pub fn refresh(&self) {
        let this = *self;
        spawn_local(async move {
            match ipc::call::<Vec<SourceWithPreference>>("list_sources_with_preferences", json!({}))
                .await
            {
                Ok(rows) => this.rows.set(Some(rows)),
                Err(err) => this.error.set(Some(err)),
            }
        });

        let this = *self;
        spawn_local(async move {
            match ipc::call::<Vec<InstalledExtension>>("list_extensions", json!({})).await {
                Ok(items) => this.extensions.set(Some(items)),
                Err(err) => this.error.set(Some(err)),
            }
        });

        let this = *self;
        spawn_local(async move {
            match ipc::call::<Vec<Category>>("list_categories", json!({})).await {
                Ok(items) => this.categories.set(Some(items)),
                Err(err) => this.error.set(Some(err)),
            }
        });
    }

    pub fn preference_untracked(&self, source_id: &str) -> Option<SourcePreference> {
        self.rows.get_untracked().and_then(|rows| {
            rows.into_iter()
                .find(|row| row.info.id == source_id)
                .map(|row| row.preference)
        })
    }

    pub fn preference(&self, source_id: &str) -> Option<SourcePreference> {
        self.rows.get().and_then(|rows| {
            rows.into_iter()
                .find(|row| row.info.id == source_id)
                .map(|row| row.preference)
        })
    }

    pub fn set_preference(&self, preference: SourcePreference) {
        let this = *self;

        this.rows.update(|rows| {
            if let Some(rows) = rows.as_mut() {
                if let Some(row) = rows
                    .iter_mut()
                    .find(|row| row.info.id == preference.source_id)
                {
                    row.preference = preference.clone();
                }
            }
        });

        spawn_local(async move {
            let args = json!({ "preference": preference });
            if let Err(err) = ipc::call_unit("set_source_preference", args).await {
                this.error.set(Some(err));
                this.refresh();
            }
        });
    }

    pub fn refresh_filters(&self, source_id: String) {
        let this = *self;
        let cache = BrowseCache::expect();

        this.refreshing_filters.set(true);
        spawn_local(async move {
            let args = json!({ "sourceId": source_id.clone() });
            match ipc::call_unit("invalidate_source_filters", args).await {
                Ok(()) => {
                    // The backend row is only half of it -- the browse screen
                    // holds its own copy for an hour, and this action exists to
                    // retire exactly that.
                    cache.forget_filters(&source_id);
                    this.notice.set(Some("Filters refreshed".to_owned()));
                }
                Err(err) => this.error.set(Some(err)),
            }
            this.refreshing_filters.set(false);
        });
    }
}

#[derive(Clone, Copy)]
pub struct SourceSettingsState {
    pub data: RwSignal<Option<SourceSettings>>,
    pub draft: RwSignal<Option<BTreeMap<String, String>>>,
    pub saving: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
}

impl SourceSettingsState {
    pub fn new(source_id: String) -> Self {
        let state = Self {
            data: RwSignal::new(None),
            draft: RwSignal::new(None),
            saving: RwSignal::new(false),
            error: RwSignal::new(None),
        };

        spawn_local(async move {
            let args = json!({ "sourceId": source_id });
            match ipc::call::<SourceSettings>("get_source_settings", args).await {
                Ok(data) => state.data.set(Some(data)),
                Err(err) => state.error.set(Some(err)),
            }
        });

        state
    }

    pub fn save(&self, source_id: String) {
        let Some(values) = self.draft.get_untracked() else {
            return;
        };

        let state = *self;
        state.saving.set(true);
        spawn_local(async move {
            let args = json!({ "sourceId": source_id, "values": values });
            match ipc::call_unit("save_source_settings", args).await {
                Ok(()) => {
                    state.data.update(|data| {
                        if let Some(data) = data.as_mut() {
                            data.values = values.clone().into_iter().collect();
                        }
                    });
                    state.draft.set(None);
                }
                Err(err) => state.error.set(Some(err)),
            }
            state.saving.set(false);
        });
    }
}
