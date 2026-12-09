use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptos::wasm_bindgen::closure::Closure;
use leptos::web_sys::{Event, EventTarget, HtmlElement, HtmlInputElement, HtmlTextAreaElement};

/// Text fields keep the webview's own menu and shortcuts, or cut/copy/paste
/// becomes unreachable for anyone who does not know the keys.
fn is_editable(target: Option<EventTarget>) -> bool {
    let Some(target) = target else {
        return false;
    };

    target.dyn_ref::<HtmlInputElement>().is_some()
        || target.dyn_ref::<HtmlTextAreaElement>().is_some()
        || target
            .dyn_ref::<HtmlElement>()
            .is_some_and(|element| element.is_content_editable())
}

/// Listens on `window` in the capture phase for as long as the calling owner
/// lives, so the app's own handlers never see an event this lets through late.
fn capture(event: &'static str, handler: impl FnMut(Event) + 'static) {
    let Some(window) = leptos::web_sys::window() else {
        return;
    };

    let handler = StoredValue::new_local(Closure::<dyn FnMut(Event)>::new(handler));

    handler.with_value(|handler| {
        let _ = window.add_event_listener_with_callback_and_bool(
            event,
            handler.as_ref().unchecked_ref(),
            true,
        );
    });

    on_cleanup(move || {
        handler.try_with_value(|handler| {
            let _ = window.remove_event_listener_with_callback_and_bool(
                event,
                handler.as_ref().unchecked_ref(),
                true,
            );
        });
    });
}

pub fn install() {
    // Not gated on the build: WKWebView blanks the window when it opens its own
    // menu over a <button>, which took out every right-click menu on macOS in
    // dev while packaged builds were fine.
    capture("contextmenu", |event| {
        if !is_editable(event.target()) {
            event.prevent_default();
        }
    });

    #[cfg(not(debug_assertions))]
    capture("keydown", |event| {
        let Some(event) = event.dyn_ref::<leptos::web_sys::KeyboardEvent>() else {
            return;
        };

        if blocks_devtools(event) {
            event.prevent_default();
        }
    });
}

#[cfg(not(debug_assertions))]
fn blocks_devtools(event: &leptos::web_sys::KeyboardEvent) -> bool {
    let key = event.key().to_uppercase();
    let modifier = event.ctrl_key() || event.meta_key();

    if key == "F12"
        || (modifier && event.shift_key() && matches!(key.as_str(), "I" | "J" | "C"))
        || (event.meta_key() && event.alt_key() && matches!(key.as_str(), "I" | "C"))
    {
        return true;
    }

    // View source. Ctrl+U also erases the line in a GTK text field, so
    // editable targets are left alone.
    modifier && key == "U" && !is_editable(event.target())
}
