use leptos::prelude::*;

use crate::components::nc::skeleton::Skeleton;
use crate::components::settings::SettingsTabs;
use crate::services::settings::SettingsStore;

mod appearance;
pub mod backup;
mod developer;
mod downloads;
mod extensions;
mod library;
pub mod library_lock;
mod network_log;
mod reader;
mod source_settings_form;
mod sources;
pub mod sync;
mod system;

use appearance::AppearanceSection;
use developer::DeveloperSection;
use downloads::DownloadsSection;
use extensions::ExtensionSection;
use library::LibrarySection;
use reader::ReaderSection;
use sources::SourceSection;
use system::SystemSection;

#[component]
pub fn SettingsSection(#[prop(into)] tab: Signal<SettingsTabs>) -> impl IntoView {
    let loaded = SettingsStore::expect().loaded();

    view! {
        <Show when=move || loaded.get() fallback=|| view! { <Skeleton class="h-64" /> }>
            <Section tab=tab />
        </Show>
    }
}

#[component]
fn Section(#[prop(into)] tab: Signal<SettingsTabs>) -> impl IntoView {
    move || match tab.get() {
        SettingsTabs::Appearance => view! { <AppearanceSection /> }.into_any(),
        SettingsTabs::Reader => view! { <ReaderSection /> }.into_any(),
        SettingsTabs::Library => view! { <LibrarySection /> }.into_any(),
        SettingsTabs::System => view! { <SystemSection /> }.into_any(),
        SettingsTabs::Downloads => view! { <DownloadsSection /> }.into_any(),
        SettingsTabs::Extensions => view! { <ExtensionSection /> }.into_any(),
        SettingsTabs::Developer => view! { <DeveloperSection /> }.into_any(),
        SettingsTabs::Sources => view! { <SourceSection /> }.into_any(),
    }
}
