use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_dto::settings::system::ImageCacheLimit;
use serde_json::json;

use crate::components::settings::components::{
    SettingAction, SettingGroup, SettingRow, SettingSelect, SettingSwitch,
};
use crate::components::settings::sections::backup::BackupGroup;
use crate::components::settings::sections::sync::SyncGroup;
use crate::services::cache::{ImageCache, format_bytes};
use crate::services::ipc;
use crate::services::self_update::SelfUpdate;
use crate::services::settings::SettingsStore;

const CACHE_LIMITS: [ImageCacheLimit; 5] = [
    ImageCacheLimit::Off,
    ImageCacheLimit::Mb256,
    ImageCacheLimit::Mb512,
    ImageCacheLimit::Gb1,
    ImageCacheLimit::Gb2,
];

fn limit_name(limit: ImageCacheLimit) -> &'static str {
    match limit {
        ImageCacheLimit::Off => "Off",
        ImageCacheLimit::Mb256 => "Mb256",
        ImageCacheLimit::Mb512 => "Mb512",
        ImageCacheLimit::Gb1 => "Gb1",
        ImageCacheLimit::Gb2 => "Gb2",
    }
}

fn limit_label(limit: ImageCacheLimit) -> &'static str {
    match limit {
        ImageCacheLimit::Off => "Off",
        ImageCacheLimit::Mb256 => "256 MB",
        ImageCacheLimit::Mb512 => "512 MB",
        ImageCacheLimit::Gb1 => "1 GB",
        ImageCacheLimit::Gb2 => "2 GB",
    }
}

#[component]
pub fn SystemSection() -> impl IntoView {
    let store = SettingsStore::expect();

    view! {
        <SettingGroup title="General">
            <AppUpdates />
        </SettingGroup>

        <SettingGroup title="Advanced">
            <SettingSwitch
                label="Developer mode"
                description="Show the Developer section for inspecting app state and database tables"
                checked=store.bind(|s| s.system.developer_mode, |s, v| s.system.developer_mode = v)
            />
        </SettingGroup>

        <SettingGroup title="Experimental">
            <ExperimentalBypass />
        </SettingGroup>

        <SettingGroup title="Backup">
            <BackupGroup />
        </SettingGroup>

        <SettingGroup title="Sync">
            <SyncGroup />
        </SettingGroup>

        <SettingGroup title="Cover cache">
            <SettingSelect
                label="Maximum size"
                description="Keep covers on disk so they survive a restart. Oldest covers are dropped first once the limit is reached."
                value=store
                    .bind_text(
                        |s| limit_name(s.system.image_cache_limit),
                        |s, v| {
                            s.system.image_cache_limit = CACHE_LIMITS
                                .into_iter()
                                .find(|l| limit_name(*l) == v)
                                .unwrap_or_default()
                        },
                    )
                options=CACHE_LIMITS.into_iter().map(|l| (limit_name(l), limit_label(l))).collect()
            />
            <ClearCache />
        </SettingGroup>
    }
}

#[component]
fn AppUpdates() -> impl IntoView {
    let store = SettingsStore::expect();
    let app = SelfUpdate::expect();

    let version = Signal::derive(move || app.version.get().unwrap_or_else(|| "unknown".to_owned()));

    view! {
        <SettingRow label="Version" description="The version of nomanga that is running">
            <span class="text-sm text-muted-foreground">{move || version.get()}</span>
        </SettingRow>

        <Show when=move || app.supported.get()>
            <SettingSwitch
                label="Check for app updates automatically when launched"
                checked=store
                    .bind(|s| s.system.update_on_startup, |s, v| s.system.update_on_startup = v)
            />
            <SettingAction
                label="App updates"
                description=Signal::derive(move || match app.available.get() {
                    Some(info) => format!("Version {} is available.", info.version),
                    None => "Look for a newer version of nomanga.".to_owned(),
                })
                action_label=Signal::derive(move || {
                    if app.installing.get() {
                        "Installing…".to_owned()
                    } else if app.checking.get() {
                        "Checking…".to_owned()
                    } else if app.available.get().is_some() {
                        "Install and restart".to_owned()
                    } else {
                        "Check for updates".to_owned()
                    }
                })
                disabled=Signal::derive(move || app.checking.get() || app.installing.get())
                on_action=Callback::new(move |_| {
                    if app.available.get_untracked().is_some() {
                        app.install();
                    } else {
                        app.check_manually();
                    }
                })
            />
        </Show>
    }
}

#[component]
fn ClearCache() -> impl IntoView {
    let cache = ImageCache::expect();
    cache.ensure_loaded();

    let cached =
        Signal::derive(move || cache.stats.get().map(|s| s.file_count).unwrap_or_default());
    let description = Signal::derive(move || match cached.get() {
        0 => "Nothing cached yet.".to_owned(),
        1 => format!(
            "1 cover · {}",
            format_bytes(cache.stats.get().map(|s| s.total_bytes).unwrap_or_default())
        ),
        n => format!(
            "{n} covers · {}",
            format_bytes(cache.stats.get().map(|s| s.total_bytes).unwrap_or_default())
        ),
    });

    view! {
        <SettingAction
            label="Cached covers"
            description=description
            action_label=Signal::derive(move || {
                if cache.clearing.get() { "Clearing…".to_owned() } else { "Clear cache".to_owned() }
            })
            disabled=Signal::derive(move || cache.clearing.get() || cached.get() == 0)
            on_action=Callback::new(move |_| cache.clear())
        />
    }
}

#[component]
fn ExperimentalBypass() -> impl IntoView {
    let store = SettingsStore::expect();
    let unreliable = RwSignal::new(false);

    spawn_local(async move {
        if let Ok(flag) = ipc::call::<bool>("challenge_bypass_known_unreliable", json!({})).await {
            unreliable.try_set(flag);
        }
    });

    view! {
        <SettingSwitch
            label="Browser check bypass (unstable)"
            description="Lets sources behind a Cloudflare browser check be verified in a separate window. Experimental and unstable: it may fail, hang, or show a blank window."
            checked=store
                .bind(
                    |s| s.system.experimental_cloudflare_bypass,
                    |s, v| s.system.experimental_cloudflare_bypass = v,
                )
        />
        <Show when=move || unreliable.get()>
            <p class="pb-4 text-destructive text-xs">
                "On Linux this is known not to work reliably — the check window can render blank, especially under Wayland. Turning it on takes effect after a restart, and lowers rendering performance while it stays on."
            </p>
        </Show>
    }
}
