use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI__", "os"], js_name = platform)]
    fn os_platform() -> Result<String, JsValue>;

    type AppWindow;

    #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI__", "window"], js_name = getCurrentWindow)]
    fn get_current_window() -> Result<AppWindow, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn minimize(this: &AppWindow) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch, js_name = toggleMaximize)]
    async fn toggle_maximize(this: &AppWindow) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn close(this: &AppWindow) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch, js_name = isMaximized)]
    async fn is_maximized(this: &AppWindow) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch, js_name = isFullscreen)]
    async fn is_fullscreen(this: &AppWindow) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch, js_name = setFullscreen)]
    async fn set_fullscreen(this: &AppWindow, on: bool) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch, js_name = onResized)]
    async fn on_resized(this: &AppWindow, handler: &JsValue) -> Result<JsValue, JsValue>;
}

/// Every entry point here is `catch`-ed and falls back rather than unwrapping:
/// a missing `__TAURI__` global throws, and an unhandled throw out of wasm
/// takes the whole app down instead of just the window controls.
pub fn is_mac() -> bool {
    os_platform().map(|os| os == "macos").unwrap_or(false)
}

pub async fn window_controls() -> nomanga_dto::window::WindowControlsLayout {
    crate::services::ipc::call("window_controls", serde_json::json!({}))
        .await
        .unwrap_or_else(|_| nomanga_dto::window::WindowControlsLayout {
            native_left_inset: is_mac(),
            ..Default::default()
        })
}

pub async fn minimize_window() {
    if let Ok(win) = get_current_window() {
        let _ = win.minimize().await;
    }
}

pub async fn toggle_maximize_window() {
    if let Ok(win) = get_current_window() {
        let _ = win.toggle_maximize().await;
    }
}

pub async fn close_window() {
    if let Ok(win) = get_current_window() {
        let _ = win.close().await;
    }
}

pub async fn maximized() -> bool {
    let Ok(win) = get_current_window() else {
        return false;
    };

    win.is_maximized()
        .await
        .ok()
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
}

pub async fn fullscreen() -> bool {
    let Ok(win) = get_current_window() else {
        return false;
    };

    win.is_fullscreen()
        .await
        .ok()
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
}

pub async fn set_fullscreen_window(on: bool) {
    if let Ok(win) = get_current_window() {
        let _ = win.set_fullscreen(on).await;
    }
}

/// Same bargain as `ipc::listen`: the closure is handed to JS for the life of
/// the page rather than reclaimed, because the unlisten handle would have to
/// outlive it to be usable.
pub fn on_resized<F>(mut on: F)
where
    F: FnMut() + 'static,
{
    let handler = Closure::<dyn FnMut(JsValue)>::new(move |_: JsValue| on());
    let js = handler.as_ref().clone();
    handler.forget();

    leptos::task::spawn_local(async move {
        if let Ok(win) = get_current_window() {
            let _ = win.on_resized(&js).await;
        }
    });
}
