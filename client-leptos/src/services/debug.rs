use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_dto::debug::{CallLogState, DebugState, TablePage};
use serde_json::json;

use crate::services::ipc;

fn today() -> String {
    js_sys::Date::new_0()
        .to_iso_string()
        .as_string()
        .map(|iso| iso.chars().take(10).collect())
        .unwrap_or_default()
}

#[derive(Clone, Copy)]
pub struct Debug {
    pub state: RwSignal<Option<DebugState>>,
    pub error: RwSignal<Option<String>>,
    pub notice: RwSignal<Option<String>>,
}

impl Debug {
    pub fn provide() -> Self {
        let debug = Self {
            state: RwSignal::new(None),
            error: RwSignal::new(None),
            notice: RwSignal::new(None),
        };

        provide_context(debug);
        debug
    }

    pub fn expect() -> Self {
        expect_context::<Self>()
    }

    pub fn ensure_loaded(&self) {
        if self.state.get_untracked().is_some() {
            return;
        }

        let this = *self;
        spawn_local(async move {
            match ipc::call::<DebugState>("debug_state", json!({})).await {
                Ok(state) => this.state.set(Some(state)),
                Err(err) => this.error.set(Some(err)),
            }
        });
    }
}

#[derive(Clone, Copy)]
pub struct TableBrowserState {
    pub name: RwSignal<String>,
    pub page: RwSignal<u32>,
    pub data: RwSignal<Option<TablePage>>,
    pub exporting: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    pub notice: RwSignal<Option<String>>,
}

impl TableBrowserState {
    pub fn new(first: String) -> Self {
        let browser = Self {
            name: RwSignal::new(first),
            page: RwSignal::new(0),
            data: RwSignal::new(None),
            exporting: RwSignal::new(false),
            error: RwSignal::new(None),
            notice: RwSignal::new(None),
        };

        Effect::new(move |_| {
            let name = browser.name.get();
            let page = browser.page.get();
            spawn_local(async move {
                let args = json!({ "name": name, "page": page });
                match ipc::call::<TablePage>("debug_table", args).await {
                    Ok(data) => browser.data.set(Some(data)),
                    Err(err) => browser.error.set(Some(err)),
                }
            });
        });

        browser
    }

    pub fn export(&self, columns: Vec<String>, rows: Vec<Vec<Option<String>>>) {
        let browser = *self;
        let table = self.name.get_untracked();
        let count = rows.len();

        browser.exporting.set(true);
        spawn_local(async move {
            let default_path = format!("nomanga-{table}-{}.json", today());
            match ipc::save_file(&default_path, "JSON", &["json"]).await {
                Ok(Some(path)) => {
                    let args = json!({
                        "path": path,
                        "table": table,
                        "columns": columns,
                        "rows": rows,
                    });
                    match ipc::call_unit("export_table_rows", args).await {
                        Ok(()) => browser.notice.set(Some(format!("Exported {count} rows"))),
                        Err(err) => browser.error.set(Some(err)),
                    }
                }
                Ok(None) => {}
                Err(err) => browser.error.set(Some(err)),
            }
            browser.exporting.set(false);
        });
    }
}

#[derive(Clone, Copy)]
pub struct CallLog {
    pub state: RwSignal<Option<CallLogState>>,
    pub busy: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    pub notice: RwSignal<Option<String>>,
}

impl CallLog {
    pub fn provide() -> Self {
        let log = Self {
            state: RwSignal::new(None),
            busy: RwSignal::new(false),
            error: RwSignal::new(None),
            notice: RwSignal::new(None),
        };

        provide_context(log);
        log
    }

    pub fn expect() -> Self {
        expect_context::<Self>()
    }

    pub fn ensure_loaded(&self) {
        if self.state.get_untracked().is_none() {
            self.refresh();
        }
    }

    pub fn refresh(&self) {
        let log = *self;
        spawn_local(async move {
            match ipc::call::<CallLogState>("call_log", json!({})).await {
                Ok(state) => log.state.set(Some(state)),
                Err(err) => log.error.set(Some(err)),
            }
        });
    }

    pub fn set_recording(&self, on: bool) {
        let log = *self;
        spawn_local(async move {
            if let Err(err) = ipc::call_unit("set_call_recording", json!({ "on": on })).await {
                log.error.set(Some(err));
            }
            log.refresh();
        });
    }

    pub fn clear(&self) {
        let log = *self;
        spawn_local(async move {
            if let Err(err) = ipc::call_unit("clear_call_log", json!({})).await {
                log.error.set(Some(err));
            }
            log.refresh();
        });
    }

    pub fn export(&self) {
        let log = *self;
        log.busy.set(true);
        spawn_local(async move {
            match ipc::save_file(
                &format!("nomanga-network-{}.json", today()),
                "JSON",
                &["json"],
            )
            .await
            {
                Ok(Some(path)) => {
                    match ipc::call_unit("export_call_log", json!({ "path": path })).await {
                        Ok(()) => log.notice.set(Some("Network log exported".to_owned())),
                        Err(err) => log.error.set(Some(err)),
                    }
                }
                Ok(None) => {}
                Err(err) => log.error.set(Some(err)),
            }
            log.busy.set(false);
        });
    }
}

#[derive(Clone, Copy)]
pub struct LibraryLock {
    pub is_set: RwSignal<Option<bool>>,
    pub busy: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    pub notice: RwSignal<Option<String>>,
}

impl LibraryLock {
    pub fn provide() -> Self {
        let lock = Self {
            is_set: RwSignal::new(None),
            busy: RwSignal::new(false),
            error: RwSignal::new(None),
            notice: RwSignal::new(None),
        };

        provide_context(lock);
        lock
    }

    pub fn expect() -> Self {
        expect_context::<Self>()
    }

    pub fn ensure_loaded(&self) {
        if self.is_set.get_untracked().is_none() {
            self.refresh();
        }
    }

    pub fn refresh(&self) {
        let lock = *self;
        spawn_local(async move {
            match ipc::call::<bool>("library_lock_is_set", json!({})).await {
                Ok(value) => lock.is_set.set(Some(value)),
                Err(err) => lock.error.set(Some(err)),
            }
        });
    }

    /// `current` is what the existing password has to be; `None` is only valid
    /// when none is set yet.
    pub fn set_password(&self, current: Option<String>, password: String) {
        let lock = *self;
        let changing = current.is_some();

        lock.busy.set(true);
        spawn_local(async move {
            let args = json!({ "current": current, "password": password });
            match ipc::call_unit("set_library_password", args).await {
                Ok(()) => {
                    let word = if changing { "changed" } else { "set" };
                    lock.notice.set(Some(format!("Password {word}")));
                    lock.refresh();
                }
                Err(err) => lock.error.set(Some(err)),
            }
            lock.busy.set(false);
        });
    }

    pub fn clear(&self) {
        let lock = *self;
        lock.busy.set(true);
        spawn_local(async move {
            match ipc::call_unit("clear_library_lock", json!({})).await {
                Ok(()) => lock.notice.set(Some("Library lock reset".to_owned())),
                Err(err) => lock.error.set(Some(err)),
            }
            lock.busy.set(false);
            lock.refresh();
        });
    }
}
