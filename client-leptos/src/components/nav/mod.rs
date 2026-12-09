use leptos::prelude::*;

use super::nc::sidebar::*;

mod downloads;
mod downloads_dialog;
mod main;
mod progress_parts;
mod updates;
mod updates_dialog;

use downloads::NavDownloads;
use main::{NavMain, NavSettings};
use updates::NavUpdates;

#[component]
pub fn AppSidebar() -> impl IntoView {
    view! {
        <Sidebar variant=SidebarVariant::Inset>
            <SidebarContent class="pt-1">
                <NavMain />
            </SidebarContent>

            <SidebarFooter class="gap-0 p-0">
                <NavSettings />
                <NavDownloads />
                <NavUpdates />
            </SidebarFooter>

            <SidebarRail />
        </Sidebar>
    }
}
