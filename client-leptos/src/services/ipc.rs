use serde::de::DeserializeOwned;
use serde_json::Value;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI__", "core"])]
    async fn invoke(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = convertFileSrc)]
    fn convert_file_src(path: &str, protocol: &str) -> String;
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI__", "dialog"], js_name = open)]
    async fn dialog_open(options: JsValue) -> Result<JsValue, JsValue>;
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI__", "dialog"], js_name = save)]
    async fn dialog_save(options: JsValue) -> Result<JsValue, JsValue>;
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(catch, js_namespace = ["window", "__TAURI__", "event"], js_name = listen)]
    async fn event_listen(event: &str, handler: &JsValue) -> Result<JsValue, JsValue>;
}

/// Subscribes for the life of the page. The closure is handed to JS and never
/// reclaimed, which is the only safe option: dropping it while the listener
/// still holds it would be a call into freed memory.
pub fn listen<F>(event: &'static str, mut on: F)
where
    F: FnMut(Value) + 'static,
{
    let handler = Closure::<dyn FnMut(JsValue)>::new(move |payload: JsValue| {
        let json = js_sys::JSON::stringify(&payload)
            .map(String::from)
            .unwrap_or_else(|_| "null".to_owned());

        if let Ok(value) = serde_json::from_str::<Value>(&json) {
            on(value.get("payload").cloned().unwrap_or(Value::Null));
        }
    });

    let js = handler.as_ref().clone();
    handler.forget();

    leptos::task::spawn_local(async move {
        let _ = event_listen(event, &js).await;
    });
}

pub async fn save_file(
    default_path: &str,
    filter_name: &str,
    extensions: &[&str],
) -> Result<Option<String>, String> {
    let options = serde_json::json!({
        "defaultPath": default_path,
        "filters": [{ "name": filter_name, "extensions": extensions }],
    });

    let options = js_sys::JSON::parse(&options.to_string()).map_err(describe)?;
    let picked = dialog_save(options).await.map_err(describe)?;

    Ok(picked.as_string())
}

pub async fn pick_folder() -> Result<Option<String>, String> {
    let options = serde_json::json!({ "directory": true, "multiple": false });

    let options = js_sys::JSON::parse(&options.to_string()).map_err(describe)?;
    let picked = dialog_open(options).await.map_err(describe)?;

    Ok(picked.as_string())
}

pub async fn open_file(filter_name: &str, extensions: &[&str]) -> Result<Option<String>, String> {
    let options = serde_json::json!({
        "multiple": false,
        "filters": [{ "name": filter_name, "extensions": extensions }],
    });

    let options = js_sys::JSON::parse(&options.to_string()).map_err(describe)?;
    let picked = dialog_open(options).await.map_err(describe)?;

    Ok(picked.as_string())
}

pub fn file_src(path: &str, protocol: &str) -> String {
    convert_file_src(path, protocol)
}

pub async fn call<T: DeserializeOwned>(cmd: &str, args: Value) -> Result<T, String> {
    let args = js_sys::JSON::parse(&args.to_string()).map_err(describe)?;

    let value = invoke(cmd, args).await.map_err(describe)?;

    let json = js_sys::JSON::stringify(&value)
        .map(String::from)
        .unwrap_or_else(|_| "null".to_owned());

    serde_json::from_str(&json).map_err(|e| format!("{cmd}: {e}"))
}

pub async fn call_unit(cmd: &str, args: Value) -> Result<(), String> {
    call::<serde_json::Value>(cmd, args).await.map(|_| ())
}

fn describe(err: JsValue) -> String {
    if let Some(text) = err.as_string() {
        return text;
    }

    js_sys::JSON::stringify(&err)
        .map(String::from)
        .unwrap_or_else(|_| "unknown error".to_owned())
}
