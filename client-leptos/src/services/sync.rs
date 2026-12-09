use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_dto::backup::ImportReport;
use nomanga_dto::sync::SyncStatus;
use serde_json::json;

use crate::services::ipc;

/// Snapshot exchange through a shared folder. Built by the Settings group that
/// draws it rather than provided globally -- nothing else in the app reads it.
#[derive(Clone, Copy)]
pub struct Sync {
    pub status: RwSignal<Option<SyncStatus>>,
    pub pushing: RwSignal<bool>,
    pub pulling: RwSignal<bool>,
    pub saving_hooks: RwSignal<bool>,
    /// Set when a pull lands, which is what asks for the restart.
    pub pulled: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    pub notice: RwSignal<Option<String>>,
}

impl Sync {
    pub fn load() -> Self {
        let sync = Self {
            status: RwSignal::new(None),
            pushing: RwSignal::new(false),
            pulling: RwSignal::new(false),
            saving_hooks: RwSignal::new(false),
            pulled: RwSignal::new(false),
            error: RwSignal::new(None),
            notice: RwSignal::new(None),
        };

        sync.refresh();
        sync
    }

    pub fn refresh(&self) {
        let sync = *self;
        spawn_local(async move {
            match ipc::call::<SyncStatus>("sync_status", json!({})).await {
                Ok(status) => sync.status.set(Some(status)),
                Err(err) => sync.error.set(Some(err)),
            }
        });
    }

    pub fn pick_folder(&self) {
        let sync = *self;
        spawn_local(async move {
            let picked = match ipc::pick_folder().await {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(err) => {
                    sync.error.set(Some(err));
                    return;
                }
            };

            match ipc::call_unit("set_sync_folder", json!({ "path": picked })).await {
                Ok(()) => sync.refresh(),
                Err(err) => sync.error.set(Some(err)),
            }
        });
    }

    /// Both legs answer with the new state, so the row they are read from is
    /// current without a second round trip.
    pub fn push(&self) {
        let sync = *self;
        sync.pushing.set(true);

        spawn_local(async move {
            match ipc::call::<SyncStatus>("sync_push", json!({})).await {
                Ok(status) => {
                    sync.status.set(Some(status));
                    sync.notice.set(Some("Snapshot pushed".to_owned()));
                }
                Err(err) => sync.error.set(Some(err)),
            }
            sync.pushing.set(false);
        });
    }

    pub fn pull(&self) {
        let sync = *self;
        sync.pulling.set(true);

        spawn_local(async move {
            match ipc::call::<ImportReport>("sync_pull", json!({})).await {
                Ok(_) => {
                    sync.pulled.set(true);
                    sync.refresh();
                }
                Err(err) => sync.error.set(Some(err)),
            }
            sync.pulling.set(false);
        });
    }

    pub fn set_hooks(&self, post_push: Option<String>, pre_pull: Option<String>) {
        let sync = *self;
        sync.saving_hooks.set(true);

        spawn_local(async move {
            let args = json!({ "postPush": post_push, "prePull": pre_pull });
            match ipc::call_unit("set_sync_hooks", args).await {
                Ok(()) => {
                    sync.notice.set(Some("Sync commands saved".to_owned()));
                    sync.refresh();
                }
                Err(err) => sync.error.set(Some(err)),
            }
            sync.saving_hooks.set(false);
        });
    }
}
