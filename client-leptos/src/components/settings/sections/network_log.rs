use leptos::prelude::*;
use nomanga_dto::debug::CallEntry;

use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::skeleton::Skeleton;
use crate::components::nc::switch::Switch;
use crate::services::cache::format_bytes;
use crate::services::debug::CallLog;

fn status_tone(entry: &CallEntry) -> &'static str {
    if entry.error.is_some() {
        return "text-destructive";
    }

    match entry.status.unwrap_or(0) {
        200..=299 => "text-emerald-600 dark:text-emerald-400",
        s if s >= 400 => "text-destructive",
        _ => "text-muted-foreground",
    }
}

fn local_time(at: &str) -> String {
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_str(at));
    date.to_locale_time_string("default")
        .as_string()
        .unwrap_or_else(|| at.to_owned())
}

#[component]
pub fn NetworkLog() -> impl IntoView {
    let log = CallLog::expect();
    log.ensure_loaded();

    // Entries carry response bodies — the host caps them at 200 × 256 KB, and
    // wasm memory never shrinks — so this copy goes when the tab does.
    on_cleanup(move || log.state.set(None));

    view! {
        <Show
            when=move || log.state.get().is_some()
            fallback=|| view! { <Skeleton class="h-24" /> }
        >
            <NetworkLogBody log=log />
        </Show>
    }
}

/// Split out so the recording switch is created only once the log has loaded —
/// a signal seeded `false` and corrected afterwards replays the toggle animation.
#[component]
fn NetworkLogBody(log: CallLog) -> impl IntoView {
    let recording = RwSignal::new(
        log.state
            .get_untracked()
            .map(|s| s.recording)
            .unwrap_or(false),
    );
    Effect::new(move |_| {
        let on = log.state.get().map(|s| s.recording).unwrap_or(false);
        if recording.get_untracked() != on {
            recording.set(on);
        }
    });
    Effect::new(move |_| {
        let on = recording.get();
        if log.state.get_untracked().is_some_and(|s| s.recording != on) {
            log.set_recording(on);
        }
    });

    let entries = Signal::derive(move || log.state.get().map(|s| s.entries).unwrap_or_default());

    view! {
        <div class="space-y-3 py-3">
            <div class="flex items-center gap-3">
                <Switch checked=recording />
                <div class="min-w-0 flex-1">
                    <p class="font-medium text-sm">"Record extension requests"</p>
                    <p class="text-muted-foreground text-xs">
                        "Every fetch an extension makes, with the raw response. Off by default — bodies are held in memory. Export strips credential headers so the file is safe to attach to an issue."
                    </p>
                </div>
                <Button
                    size=ButtonSize::Sm
                    variant=ButtonVariant::Outline
                    disabled=Signal::derive(move || entries.get().is_empty() || log.busy.get())
                    on_click=Callback::new(move |_| log.export())
                >
                    {move || if log.busy.get() { "Exporting…" } else { "Export" }}
                </Button>
                <Button
                    size=ButtonSize::Sm
                    variant=ButtonVariant::Outline
                    disabled=Signal::derive(move || entries.get().is_empty())
                    on_click=Callback::new(move |_| log.clear())
                >
                    "Clear"
                </Button>
            </div>

            <Show
                when=move || { !entries.get().is_empty() }
                fallback=move || {
                    view! {
                        <p class="py-6 text-center text-muted-foreground text-sm">
                            {move || {
                                if recording.get() {
                                    "Recording. Browse a source and requests will appear here."
                                } else {
                                    "Nothing recorded."
                                }
                            }}
                        </p>
                    }
                }
            >
                <div class="divide-y divide-border rounded border border-border">
                    {move || {
                        entries
                            .get()
                            .into_iter()
                            .map(|entry| view! { <CallRow entry=entry /> })
                            .collect_view()
                    }}
                </div>
            </Show>
        </div>
    }
}

#[component]
fn CallRow(entry: CallEntry) -> impl IntoView {
    let open = RwSignal::new(false);
    let entry = StoredValue::new(entry);

    let tone = entry.with_value(status_tone);
    let method = entry.with_value(|e| e.method.clone());
    let url = entry.with_value(|e| e.url.clone());
    let status = entry.with_value(|e| match (&e.error, e.status) {
        (Some(_), _) => "err".to_owned(),
        (None, Some(status)) => status.to_string(),
        (None, None) => "—".to_owned(),
    });
    let duration = entry.with_value(|e| format!("{} ms", e.duration_ms.round()));
    let url_title = url.clone();

    view! {
        <div>
            <button
                type="button"
                class="flex w-full items-center gap-3 px-2 py-1.5 text-left hover:bg-muted/50"
                on:click=move |_| open.update(|v| *v = !*v)
            >
                <span class="w-12 shrink-0 font-mono text-muted-foreground text-xs">{method}</span>
                <span class=format!("w-10 shrink-0 font-mono text-xs tabular-nums {tone}")>
                    {status}
                </span>
                <span class="min-w-0 flex-1 truncate font-mono text-xs" title=url_title>
                    {url}
                </span>
                <span class="shrink-0 text-muted-foreground text-xs tabular-nums">{duration}</span>
            </button>

            <Show when=move || open.get()>
                <div class="space-y-3 border-border border-t bg-muted/30 px-3 py-3">
                    <div class="grid grid-cols-[7rem_1fr] gap-x-3 gap-y-1 text-xs">
                        {entry
                            .with_value(|e| {
                                let mut rows = vec![
                                    (
                                        "Source",
                                        if e.source_id.is_empty() {
                                            "—".to_owned()
                                        } else {
                                            e.source_id.clone()
                                        },
                                    ),
                                    ("When", local_time(&e.at)),
                                    (
                                        "Response",
                                        format!(
                                            "{}{}",
                                            format_bytes(e.body_bytes),
                                            if e.truncated { " (log shows the first part)" } else { "" },
                                        ),
                                    ),
                                ];
                                if let Some(error) = &e.error {
                                    rows.push(("Error", error.clone()));
                                }
                                rows
                                    .into_iter()
                                    .map(|(label, value)| {
                                        view! {
                                            <span class="text-muted-foreground">{label}</span>
                                            <span class="min-w-0 break-all font-mono">{value}</span>
                                        }
                                    })
                                    .collect_view()
                            })}
                    </div>

                    {entry
                        .with_value(|e| {
                            view! {
                                <Headers label="Request headers" rows=e.request_headers.clone() />
                                <Headers label="Response headers" rows=e.response_headers.clone() />
                            }
                        })}

                    {entry
                        .with_value(|e| {
                            (!e.body.is_empty())
                                .then(|| {
                                    let body = e.body.clone();
                                    view! {
                                        <div>
                                            <p class="mb-1 font-medium text-xs">"Body"</p>
                                            <pre class="max-h-64 overflow-auto rounded border border-border bg-background p-2 font-mono text-[11px] leading-relaxed">
                                                {body}
                                            </pre>
                                        </div>
                                    }
                                })
                        })}
                </div>
            </Show>
        </div>
    }
}

#[component]
fn Headers(label: &'static str, rows: Vec<(String, String)>) -> impl IntoView {
    (!rows.is_empty()).then(|| {
        view! {
            <div>
                <p class="mb-1 font-medium text-xs">{label}</p>
                <div class="grid grid-cols-[10rem_1fr] gap-x-3 gap-y-0.5 font-mono text-[11px]">
                    {rows
                        .into_iter()
                        .map(|(key, value)| {
                            let key_title = key.clone();
                            view! {
                                <span class="truncate text-muted-foreground" title=key_title>
                                    {key}
                                </span>
                                <span class="min-w-0 break-all">{value}</span>
                            }
                        })
                        .collect_view()}
                </div>
            </div>
        }
    })
}
