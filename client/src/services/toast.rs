use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_dto::startup::StartupWarning;
use serde_json::json;

use crate::components::nc::toast::{ToastVariant, use_toast};
use crate::services::cache::ImageCache;
use crate::services::debug::{CallLog, Debug, LibraryLock};
use crate::services::downloads::Downloads;
use crate::services::extensions::Extensions;
use crate::services::history::History;
use crate::services::ipc;
use crate::services::library::Library;
use crate::services::self_update::SelfUpdate;
use crate::services::settings::SettingsStore;
use crate::services::sources::Sources;

/// Puts every store's `error` and `notice` on screen. Without this the services
/// report into slots nothing reads: ten of them write, and only a handful of
/// screens draw one inline.
///
/// Mounted inside both the toast provider and `Bridge`, so `use_toast` and the
/// stores both resolve.
pub fn watch_stores() {
    let settings = SettingsStore::expect();
    let sources = Sources::expect();
    let extensions = Extensions::expect();
    let downloads = Downloads::expect();
    let library = Library::expect();
    let history = History::expect();
    let images = ImageCache::expect();
    let debug = Debug::expect();
    let calls = CallLog::expect();
    let lock = LibraryLock::expect();
    let app_update = SelfUpdate::expect();

    for slot in [
        settings.error,
        sources.error,
        extensions.error,
        downloads.error,
        library.error,
        history.error,
        images.error,
        debug.error,
        calls.error,
        lock.error,
        app_update.error,
    ] {
        announce(slot);
    }

    for slot in [
        sources.notice,
        extensions.notice,
        library.notice,
        debug.notice,
        calls.notice,
        lock.notice,
        app_update.notice,
    ] {
        drain(slot);
    }
}

/// What went wrong before there was a window to say so in. The backend hands the
/// list over once, so this is called once.
pub fn announce_startup_warnings() {
    let toast = use_toast();

    spawn_local(async move {
        let warnings = ipc::call::<Vec<StartupWarning>>("take_startup_warnings", json!({})).await;

        for warning in warnings.unwrap_or_default() {
            toast
                .toast(warning.message)
                .variant(ToastVariant::Destructive)
                .show();
        }
    });
}

/// An error slot is also what a few screens draw inline -- the browse index and
/// the library both render theirs -- so it is left where it is and reported on
/// the way in. The cost is that the identical message twice running is one
/// toast; the alternative is clearing a slot a screen is mid-render on.
pub fn announce(slot: RwSignal<Option<String>>) {
    let toast = use_toast();

    Effect::new(move |previous: Option<Option<String>>| {
        let current = slot.get();

        if previous.as_ref() != Some(&current)
            && let Some(message) = current.clone()
        {
            toast
                .toast(message)
                .variant(ToastVariant::Destructive)
                .show();
        }

        current
    });
}

/// A notice has nowhere else to go -- nothing draws one inline -- so it is taken
/// out of the slot as it is raised. That is what lets the same message be
/// reported twice: refreshing filters twice is two toasts, not one that never
/// comes back.
pub fn drain(slot: RwSignal<Option<String>>) {
    let toast = use_toast();

    Effect::new(move |_| {
        let Some(message) = slot.get() else {
            return;
        };

        slot.set(None);
        toast.toast(message).show();
    });
}
