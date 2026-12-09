use leptos::prelude::*;
use nomanga_dto::settings::system::UpdateInterval;

use crate::components::settings::components::{SettingGroup, SettingSelect, SettingSwitch};
use crate::components::settings::sections::library_lock::LibraryLockGroup;
use crate::services::settings::SettingsStore;

const INTERVALS: [UpdateInterval; 4] = [
    UpdateInterval::Off,
    UpdateInterval::Every6Hours,
    UpdateInterval::Every12Hours,
    UpdateInterval::Every24Hours,
];

fn interval_name(interval: UpdateInterval) -> &'static str {
    match interval {
        UpdateInterval::Off => "Off",
        UpdateInterval::Every6Hours => "Every6Hours",
        UpdateInterval::Every12Hours => "Every12Hours",
        UpdateInterval::Every24Hours => "Every24Hours",
    }
}

fn interval_label(interval: UpdateInterval) -> &'static str {
    match interval {
        UpdateInterval::Off => "Off",
        UpdateInterval::Every6Hours => "Every 6 hours",
        UpdateInterval::Every12Hours => "Every 12 hours",
        UpdateInterval::Every24Hours => "Every 24 hours",
    }
}

#[component]
pub fn LibrarySection() -> impl IntoView {
    let store = SettingsStore::expect();

    view! {
        <SettingGroup title="General">
            <SettingSwitch
                label="Confirm removal"
                description="Prompt before deleting items from your library"
                checked=store
                    .bind(|s| s.system.confirm_removal, |s, v| s.system.confirm_removal = v)
            />
        </SettingGroup>

        <SettingGroup title="Updates">
            <SettingSwitch
                label="Check library on start"
                description="Check the library for new chapters once when the app opens"
                checked=store
                    .bind(
                        |s| s.system.check_library_on_start,
                        |s, v| s.system.check_library_on_start = v,
                    )
            />
            <SettingSelect
                label="Background updates"
                description="Automatically check the library for new chapters on a schedule"
                value=store
                    .bind_text(
                        |s| interval_name(s.system.background_updates),
                        |s, v| {
                            s.system.background_updates = INTERVALS
                                .into_iter()
                                .find(|i| interval_name(*i) == v)
                                .unwrap_or_default()
                        },
                    )
                options=INTERVALS
                    .into_iter()
                    .map(|i| (interval_name(i), interval_label(i)))
                    .collect()
            />
            <SettingSwitch
                label="Enable notifications"
                description="Notify me when background checks find new chapters"
                checked=store
                    .bind(
                        |s| s.system.enable_notifications,
                        |s, v| s.system.enable_notifications = v,
                    )
            />
        </SettingGroup>

        <SettingGroup title="Library lock">
            <LibraryLockGroup />
        </SettingGroup>
    }
}
