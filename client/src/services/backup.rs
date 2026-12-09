use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_dto::backup::{ImportMode, ImportReport};
use serde_json::json;

use crate::services::ipc;

const FILTER_NAME: &str = "nomanga backup";
const EXTENSIONS: [&str; 1] = ["backup"];

fn default_name() -> String {
    let stamp = js_sys::Date::new_0()
        .to_iso_string()
        .as_string()
        .unwrap_or_default();

    format!("nomanga-{}.backup", &stamp[..stamp.len().min(10)])
}

/// Export and restore. Not a store the rest of the app reads -- both halves are
/// one-shot actions with a file picker in front of them -- so the only state it
/// keeps is what the Settings group has to draw while one is running.
#[derive(Clone, Copy)]
pub struct Backup {
    pub exporting: RwSignal<bool>,
    pub importing: RwSignal<bool>,
    /// The file the viewer picked, waiting on the merge-or-replace answer.
    pub pending: RwSignal<Option<String>>,
    pub report: RwSignal<Option<ImportReport>>,
    pub error: RwSignal<Option<String>>,
    pub notice: RwSignal<Option<String>>,
}

impl Backup {
    pub fn new() -> Self {
        Self {
            exporting: RwSignal::new(false),
            importing: RwSignal::new(false),
            pending: RwSignal::new(None),
            report: RwSignal::new(None),
            error: RwSignal::new(None),
            notice: RwSignal::new(None),
        }
    }

    pub fn export(&self) {
        let backup = *self;

        spawn_local(async move {
            let picked = ipc::save_file(&default_name(), FILTER_NAME, &EXTENSIONS).await;

            let path = match picked {
                Ok(Some(path)) => path,
                Ok(None) => return,
                Err(err) => {
                    backup.error.set(Some(err));
                    return;
                }
            };

            backup.exporting.set(true);
            match ipc::call_unit("export_backup", json!({ "path": path })).await {
                Ok(()) => backup.notice.set(Some("Backup saved".to_owned())),
                Err(err) => backup.error.set(Some(err)),
            }
            backup.exporting.set(false);
        });
    }

    /// Picks the file, then waits: which of the two ways to apply it is a
    /// question the viewer answers before anything is written.
    pub fn pick(&self) {
        let backup = *self;

        spawn_local(async move {
            match ipc::open_file(FILTER_NAME, &EXTENSIONS).await {
                Ok(Some(path)) => backup.pending.set(Some(path)),
                Ok(None) => {}
                Err(err) => backup.error.set(Some(err)),
            }
        });
    }

    pub fn import(&self, mode: ImportMode) {
        let Some(path) = self.pending.get_untracked() else {
            return;
        };

        let backup = *self;
        backup.pending.set(None);
        backup.importing.set(true);

        spawn_local(async move {
            let args = json!({ "path": path, "mode": mode });
            match ipc::call::<ImportReport>("import_backup", args).await {
                Ok(report) => backup.report.set(Some(report)),
                Err(err) => backup.error.set(Some(err)),
            }
            backup.importing.set(false);
        });
    }
}

pub fn restart_app() {
    spawn_local(async move {
        let _ = ipc::call_unit("restart_app", json!({})).await;
    });
}
