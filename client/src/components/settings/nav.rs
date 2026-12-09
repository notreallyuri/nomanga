use leptos::prelude::*;
use phosphor_leptos::Icon;

use crate::components::settings::SettingsTabs;
use crate::components::settings::context::UISettingsContext;

pub struct SettingsSection {
    pub title: &'static str,
    pub items: &'static [SettingsTabs],
}

pub const SETTINGS_SECTIONS: &[SettingsSection] = &[
    SettingsSection {
        title: "Application",
        items: &[
            SettingsTabs::Appearance,
            SettingsTabs::Reader,
            SettingsTabs::System,
        ],
    },
    SettingsSection {
        title: "Content",
        items: &[
            SettingsTabs::Library,
            SettingsTabs::Sources,
            SettingsTabs::Extensions,
            SettingsTabs::Downloads,
        ],
    },
    SettingsSection {
        title: "Advanced",
        items: &[SettingsTabs::Developer],
    },
];

/// A plain panel rather than the app's `Sidebar`: that one wants a provider of
/// its own, and a second provider inside the dialog would bind a second
/// `Ctrl+B` and share the main sidebar's persisted open state.
#[component]
pub fn SettingsSidebar(#[prop(into)] show_developer: Signal<bool>) -> impl IntoView {
    view! {
        <aside class="flex h-full w-48 shrink-0 flex-col overflow-y-auto border-sidebar-border border-r bg-sidebar p-2 text-sidebar-foreground md:w-60">
            {SETTINGS_SECTIONS
                .iter()
                .map(|section| {
                    view! {
                        <div class="flex w-full min-w-0 flex-col p-2">
                            <div class="flex h-8 shrink-0 items-center px-2 font-medium font-mono text-muted-foreground text-xs italic">
                                {section.title}
                            </div>
                            <ul class="flex w-full min-w-0 flex-col gap-1 text-sm">
                                {section
                                    .items
                                    .iter()
                                    .copied()
                                    .map(|tab| {
                                        view! {
                                            <Show when=move || show_developer.get() || !tab.developer_only()>
                                                <SettingsNavItem tab=tab />
                                            </Show>
                                        }
                                    })
                                    .collect_view()}
                            </ul>
                        </div>
                    }
                })
                .collect_view()}
        </aside>
    }
}

#[component]
fn SettingsNavItem(tab: SettingsTabs) -> impl IntoView {
    let ctx = UISettingsContext::expect();
    let active = Signal::derive(move || ctx.active.get() == tab);

    view! {
        <li>
            <button
                type="button"
                data-active=move || active.get().to_string()
                aria-current=move || active.get().then_some("page")
                class="flex h-8 w-full cursor-pointer items-center gap-2 overflow-hidden rounded-md p-2 text-left text-sm outline-none ring-sidebar-ring hover:bg-sidebar-accent hover:text-sidebar-accent-foreground focus-visible:ring-2 data-[active=true]:bg-primary data-[active=true]:font-medium data-[active=true]:text-primary-foreground [&>span:last-child]:truncate [&>svg]:shrink-0"
                on:click=move |_| ctx.set_active(tab)
            >
                <Icon icon=tab.icon() />
                <span>{tab.label()}</span>
            </button>
        </li>
    }
}
