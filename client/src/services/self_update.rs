use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_dto::self_update::SelfUpdateInfo;
use serde_json::json;

use crate::components::nc::toast::{ToastContext, use_toast};
use crate::services::ipc;

const UPDATE_TOAST_MS: f64 = 30_000.0;

#[derive(Clone, Copy)]
pub struct SelfUpdate {
    pub supported: RwSignal<bool>,
    pub version: RwSignal<Option<String>>,
    pub available: RwSignal<Option<SelfUpdateInfo>>,
    pub checking: RwSignal<bool>,
    pub installing: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    pub notice: RwSignal<Option<String>>,
}

impl SelfUpdate {
    pub fn provide() -> Self {
        let update = Self {
            supported: RwSignal::new(false),
            version: RwSignal::new(None),
            available: RwSignal::new(None),
            checking: RwSignal::new(false),
            installing: RwSignal::new(false),
            error: RwSignal::new(None),
            notice: RwSignal::new(None),
        };

        provide_context(update);
        update.load();
        update
    }

    pub fn expect() -> Self {
        expect_context::<Self>()
    }

    fn load(&self) {
        let update = *self;
        spawn_local(async move {
            if let Ok(version) = ipc::call::<String>("app_version", json!({})).await {
                update.version.set(Some(version));
            }

            if let Ok(supported) = ipc::call::<bool>("self_update_supported", json!({})).await {
                update.supported.set(supported);
            }
        });
    }

    pub fn check_on_startup(&self) {
        self.check(false);
    }

    pub fn check_manually(&self) {
        self.check(true);
    }

    fn check(&self, manual: bool) {
        if self.checking.get_untracked() || self.installing.get_untracked() {
            return;
        }

        let update = *self;
        let toast = use_toast();
        update.checking.set(true);

        spawn_local(async move {
            let found =
                ipc::call::<Option<SelfUpdateInfo>>("check_self_update", json!({})).await;

            update.checking.set(false);

            match found {
                Ok(Some(info)) => {
                    update.available.set(Some(info.clone()));
                    update.announce(toast, info);
                }
                Ok(None) => {
                    update.available.set(None);

                    if manual {
                        update.notice.set(Some("You're up to date".to_owned()));
                    }
                }
                Err(err) => {
                    if manual {
                        update
                            .error
                            .set(Some(format!("Could not check for app updates: {err}")));
                    }
                }
            }
        });
    }

    fn announce(&self, toast: ToastContext, info: SelfUpdateInfo) {
        let update = *self;

        toast
            .toast(format!("nomanga {} is available", info.version))
            .description(&format!("You are on {}.", info.current_version))
            .duration(UPDATE_TOAST_MS)
            .action("Install and restart", move || update.install())
            .show();
    }

    pub fn install(&self) {
        if self.installing.get_untracked() {
            return;
        }

        let update = *self;
        update.installing.set(true);
        update
            .notice
            .set(Some("Downloading the update. nomanga will restart when it is done.".to_owned()));

        spawn_local(async move {
            if let Err(err) = ipc::call_unit("install_self_update", json!({})).await {
                update
                    .error
                    .set(Some(format!("Could not install the update: {err}")));
                update.installing.set(false);
            }
        });
    }
}
