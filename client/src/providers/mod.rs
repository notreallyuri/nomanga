use leptos::prelude::*;
use nocomponents::utils::theme::ThemeProvider;
use nomanga_dto::library::RefreshScope;

use crate::components::nc::toast::ToastProvider;
use crate::components::settings::context::UISettingsContext;
use crate::services::browse::BrowseCache;
use crate::services::cache::ImageCache;
use crate::services::category_lock::CategoryLock;
use crate::services::debug::{CallLog, Debug, LibraryLock};
use crate::services::deep_link::DeepLink;
use crate::services::downloads::Downloads;
use crate::services::extensions::Extensions;
use crate::services::history::History;
use crate::services::library::Library;
use crate::services::self_update::SelfUpdate;
use crate::services::settings::SettingsStore;
use crate::services::sources::Sources;
use crate::services::toast::{announce_startup_warnings, watch_stores};

pub mod theme;
mod webview_guards;

pub use theme::AppTheme;

#[component]
pub fn Providers(children: Children) -> impl IntoView {
    UISettingsContext::provide();

    view! {
        <ThemeProvider>
            <ToastProvider>
                <Bridge>{children()}</Bridge>
            </ToastProvider>
        </ThemeProvider>
    }
}

/// Inside `ThemeProvider`, so `use_theme()` resolves.
#[component]
fn Bridge(children: Children) -> impl IntoView {
    let store = SettingsStore::provide();
    AppTheme::provide(store);

    // Signals only — each service fetches on first use, and the state outlives
    // the tab that shows it.
    Sources::provide();
    Extensions::provide();
    BrowseCache::provide();
    Downloads::provide();
    let library = Library::provide();
    History::provide();
    CategoryLock::provide().start_idle_watcher(store.system());
    ImageCache::provide();
    Debug::provide();
    CallLog::provide();
    LibraryLock::provide();
    let app_update = SelfUpdate::provide();

    DeepLink::provide().start();
    webview_guards::install();

    // Once per app session, whichever route the user lands on, and only after
    // the settings load: until then `system()` reports the default, which would
    // check once anyway for a user who turned it off. Silent, because the
    // sidebar's progress listener already drives the indicator, and the
    // backend throttles per series, so a recent check makes this a no-op.
    let checked = StoredValue::new(false);
    Effect::new(move |_| {
        if checked.get_value() {
            return;
        }

        let Some(check) = store
            .settings
            .with(|settings| settings.as_ref().map(|s| s.system.check_library_on_start))
        else {
            return;
        };

        checked.set_value(true);

        if check {
            library.refresh(RefreshScope::All, false, true);
        }
    });

    let update_checked = StoredValue::new(false);
    Effect::new(move |_| {
        if update_checked.get_value() || !app_update.supported.get() {
            return;
        }

        let Some(check) = store
            .settings
            .with(|settings| settings.as_ref().map(|s| s.system.update_on_startup))
        else {
            return;
        };

        update_checked.set_value(true);

        if check {
            app_update.check_on_startup();
        }
    });

    // After the stores exist and inside the toast provider, which is the only
    // place both halves resolve.
    watch_stores();
    announce_startup_warnings();

    children()
}
