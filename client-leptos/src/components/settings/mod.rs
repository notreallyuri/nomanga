use leptos::prelude::*;
use phosphor_leptos::{
    BOOK_OPEN, BOOKS, DOWNLOAD_SIMPLE, GEAR_SIX, IconData, PALETTE, PLUGS, TERMINAL_WINDOW,
};

use crate::components::nc::dialog::*;
use crate::components::settings::context::UISettingsContext;
use crate::components::settings::nav::SettingsSidebar;
use crate::components::settings::sections::SettingsSection;
use crate::services::settings::SettingsStore;

pub mod components;
pub mod context;
mod nav;
mod sections;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTabs {
    #[default]
    Appearance,
    Reader,
    Library,
    Sources,
    Extensions,
    Downloads,
    System,
    Developer,
}

impl SettingsTabs {
    pub fn label(&self) -> &'static str {
        match self {
            SettingsTabs::Appearance => "Appearance",
            SettingsTabs::Reader => "Reader",
            SettingsTabs::Library => "Library",
            SettingsTabs::Sources => "Sources",
            SettingsTabs::Extensions => "Extensions",
            SettingsTabs::Downloads => "Downloads",
            SettingsTabs::System => "System",
            SettingsTabs::Developer => "Developer",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            SettingsTabs::Appearance => "Theme, covers, and layout density.",
            SettingsTabs::Reader => "How pages are displayed while reading.",
            SettingsTabs::Library => "Update checks, removal prompts, and locked categories.",
            SettingsTabs::Sources => "Per-source behaviour and visibility.",
            SettingsTabs::Extensions => "Installed extensions and updates.",
            SettingsTabs::Downloads => "Manage chapters saved for offline reading.",
            SettingsTabs::System => "App updates, backup, sync, and cached covers.",
            SettingsTabs::Developer => "Inspect app state, paths, and database tables.",
        }
    }

    pub fn icon(&self) -> IconData {
        match self {
            SettingsTabs::Appearance => PALETTE,
            SettingsTabs::Reader => BOOK_OPEN,
            SettingsTabs::Library => BOOKS,
            SettingsTabs::Sources => PLUGS,
            SettingsTabs::Extensions => PLUGS,
            SettingsTabs::Downloads => DOWNLOAD_SIMPLE,
            SettingsTabs::System => GEAR_SIX,
            SettingsTabs::Developer => TERMINAL_WINDOW,
        }
    }

    pub fn developer_only(&self) -> bool {
        matches!(self, SettingsTabs::Developer)
    }
}

#[component]
pub fn SettingsDialog() -> impl IntoView {
    let ctx = UISettingsContext::expect();
    let active = ctx.active;

    let system = SettingsStore::expect().system();
    let show_developer = Signal::derive(move || system.get().developer_mode);

    view! {
        <Dialog open=ctx.open>
            <DialogPortal class="flex h-[calc(100vh-8rem)] w-[calc(100vw-4rem)] max-w-none! overflow-hidden border-sidebar p-0 md:w-[calc(100vw-12rem)]">
                <DialogTitle class="sr-only">"Settings"</DialogTitle>
                <DialogDescription class="sr-only">
                    "Configure application preferences"
                </DialogDescription>

                // One row of its own: the dialog's content root lays its children
                // out with a gap, which would otherwise open between the two.
                <div class="flex min-h-0 flex-1 overflow-hidden">
                    <SettingsSidebar show_developer=show_developer />
                    <main class="relative flex min-h-0 min-w-0 flex-1 flex-col bg-background">
                        <header class="shrink-0 border-border border-b px-8 py-4">
                            <h1 class="font-bold font-heading text-2xl">
                                {move || active.get().label()}
                            </h1>
                            <p class="text-muted-foreground text-sm">
                                {move || active.get().description()}
                            </p>
                        </header>

                        <div class="min-h-0 flex-1 overflow-y-auto px-8 py-6">
                            <SettingsSection tab=active />
                        </div>
                    </main>
                </div>
            </DialogPortal>
        </Dialog>
    }
}
