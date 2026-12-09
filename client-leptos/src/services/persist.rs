use leptos::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// A signal backed by `localStorage`. Reads once at creation and writes on every
/// change; a value that fails to parse falls back rather than throwing, so a
/// stale key from an older build cannot wedge the screen that reads it.
pub fn persistent<T>(key: &'static str, fallback: T) -> RwSignal<T>
where
    T: Clone + PartialEq + Serialize + DeserializeOwned + Send + Sync + 'static,
{
    let signal = RwSignal::new(read(key).unwrap_or(fallback));

    Effect::new(move |previous: Option<T>| {
        let current = signal.get();

        // Skips the write that would only echo what was just read.
        if previous.is_some_and(|previous| previous != current) {
            write(key, &current);
        }

        current
    });

    signal
}

fn storage() -> Option<leptos::web_sys::Storage> {
    leptos::web_sys::window()?.local_storage().ok().flatten()
}

fn read<T: DeserializeOwned>(key: &str) -> Option<T> {
    let raw = storage()?.get_item(key).ok().flatten()?;
    serde_json::from_str(&raw).ok()
}

fn write<T: Serialize>(key: &str, value: &T) {
    let Some(storage) = storage() else {
        return;
    };

    // Ignores quota and availability errors — the in-memory value still works.
    if let Ok(raw) = serde_json::to_string(value) {
        let _ = storage.set_item(key, &raw);
    }
}
