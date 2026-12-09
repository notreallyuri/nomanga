use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_core::extension::repository::RepositoryExtension;
use nomanga_dto::extension::{InstalledExtension, RepositoryCatalog};
use serde_json::json;

use crate::services::ipc;
use crate::services::sources::Sources;

#[derive(Clone)]
pub struct RepositoryOffer {
    pub repository_url: String,
    pub extension: RepositoryExtension,
    pub unsupported: bool,
}

#[derive(Clone, Copy)]
pub struct Extensions {
    pub installed: RwSignal<Option<Vec<InstalledExtension>>>,
    pub catalogs: RwSignal<Option<Vec<RepositoryCatalog>>>,
    pub fetching: RwSignal<bool>,
    pub busy: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    pub notice: RwSignal<Option<String>>,
    sources: Sources,
}

impl Extensions {
    /// Lives at the app root so the catalog survives tab switches — browsing
    /// repositories is a network round trip per repository, and remounting the
    /// tab should not pay for it again.
    pub fn provide() -> Self {
        let extensions = Self {
            installed: RwSignal::new(None),
            catalogs: RwSignal::new(None),
            fetching: RwSignal::new(false),
            busy: RwSignal::new(false),
            error: RwSignal::new(None),
            notice: RwSignal::new(None),
            sources: Sources::expect(),
        };

        provide_context(extensions);
        extensions
    }

    pub fn expect() -> Self {
        expect_context::<Self>()
    }

    /// Fetches only what is still missing, so mounting the tab a second time
    /// is free.
    pub fn ensure_loaded(&self) {
        if self.installed.get_untracked().is_none() {
            self.refresh_installed();
        }
        if self.catalogs.get_untracked().is_none() {
            self.refresh_catalogs();
        }
    }

    /// Every offer the repositories carry, keyed the way the UI reads it: by
    /// extension id, so an installed one can be matched against its update.
    pub fn offers(&self) -> Signal<Vec<RepositoryOffer>> {
        let catalogs = self.catalogs;
        Signal::derive(move || {
            catalogs
                .get()
                .unwrap_or_default()
                .into_iter()
                .flat_map(|catalog| {
                    let url = catalog.repository.url.clone();
                    let unsupported = catalog.unsupported.clone();
                    catalog
                        .index
                        .into_iter()
                        .flat_map(|index| index.extensions)
                        .map(move |extension| RepositoryOffer {
                            repository_url: url.clone(),
                            unsupported: unsupported.contains(&extension.info.id),
                            extension,
                        })
                })
                .collect()
        })
    }

    pub fn refresh_installed(&self) {
        let this = *self;
        spawn_local(async move {
            match ipc::call::<Vec<InstalledExtension>>("list_extensions", json!({})).await {
                Ok(items) => this.installed.set(Some(items)),
                Err(err) => this.error.set(Some(err)),
            }
        });
    }

    /// An extension brings its sources with it and takes them away again, and
    /// those are listed by a store of their own.
    fn installed_changed(&self) {
        self.refresh_installed();
        self.sources.refresh();
    }

    pub fn refresh_catalogs(&self) {
        let this = *self;
        this.fetching.set(true);
        spawn_local(async move {
            match ipc::call::<Vec<RepositoryCatalog>>("browse_repositories", json!({})).await {
                Ok(items) => this.catalogs.set(Some(items)),
                Err(err) => this.error.set(Some(err)),
            }
            this.fetching.set(false);
        });
    }

    pub fn add_repository(&self, url: String) {
        let this = *self;
        this.busy.set(true);
        spawn_local(async move {
            match ipc::call::<serde_json::Value>("add_repository", json!({ "url": url })).await {
                Ok(index) => {
                    let name = index
                        .get("name")
                        .and_then(|n| n.as_str())
                        .unwrap_or("repository");
                    this.notice.set(Some(format!("Added {name}")));
                    this.refresh_catalogs();
                }
                Err(err) => this.error.set(Some(err)),
            }
            this.busy.set(false);
        });
    }

    pub fn remove_repository(&self, url: String) {
        let this = *self;
        spawn_local(async move {
            match ipc::call_unit("remove_repository", json!({ "url": url })).await {
                Ok(()) => {
                    this.notice.set(Some("Repository removed".to_owned()));
                    this.refresh_catalogs();
                }
                Err(err) => this.error.set(Some(err)),
            }
        });
    }

    pub fn install_from_repository(&self, url: String, extension_id: String) {
        let this = *self;
        this.busy.set(true);
        spawn_local(async move {
            let args = json!({ "url": url, "extensionId": extension_id });
            match ipc::call::<String>("install_from_repository", args).await {
                Ok(id) => {
                    this.notice.set(Some(format!("Installed {id}")));
                    this.installed_changed();
                }
                Err(err) => this.error.set(Some(err)),
            }
            this.busy.set(false);
        });
    }

    pub fn install_from_file(&self) {
        let this = *self;
        this.busy.set(true);
        spawn_local(async move {
            match ipc::open_file("Extension", &["wasm"]).await {
                Ok(Some(path)) => {
                    match ipc::call::<String>("install_extension", json!({ "wasmPath": path }))
                        .await
                    {
                        Ok(id) => {
                            this.notice.set(Some(format!("Installed {id}")));
                            this.installed_changed();
                        }
                        Err(err) => this.error.set(Some(err)),
                    }
                }
                Ok(None) => {}
                Err(err) => this.error.set(Some(err)),
            }
            this.busy.set(false);
        });
    }

    pub fn uninstall(&self, id: String, name: String) {
        let this = *self;
        this.busy.set(true);
        spawn_local(async move {
            match ipc::call_unit("uninstall_extension", json!({ "extensionId": id })).await {
                Ok(()) => {
                    this.notice.set(Some(format!("Removed {name}")));
                    this.installed_changed();
                }
                Err(err) => this.error.set(Some(err)),
            }
            this.busy.set(false);
        });
    }
}
