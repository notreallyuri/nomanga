use leptos::prelude::*;
use nocomponents::primitives::sidebar::use_sidebar;
use nocomponents::utils::types::StyledRender;
use phosphor_leptos::{DOWNLOAD_SIMPLE, Icon};

use crate::components::nav::downloads_dialog::DownloadsDialog;
use crate::components::nc::progress::Progress;
use crate::components::nc::sidebar::*;
use crate::services::downloads::{DownloadState, Downloads};

#[component]
pub fn NavDownloads() -> impl IntoView {
    let downloads = Downloads::expect();
    let sidebar = use_sidebar();
    let open = RwSignal::new(false);

    let active = downloads.active_count();
    let current = downloads.current();

    let label = Signal::derive(move || {
        let active = active.get();
        if active > 0 {
            format!("Downloading {active}")
        } else {
            "Downloads".to_owned()
        }
    });

    // Only what is actually downloading has a page count to fill a bar with; a
    // queued chapter has not been asked for yet.
    let percent = Signal::derive(move || {
        current
            .get()
            .filter(|item| item.state == DownloadState::Downloading && item.total > 0)
            .map(|item| (f64::from(item.done) / f64::from(item.total) * 100.0).round())
            .unwrap_or(0.0)
    });

    let caption = Signal::derive(move || {
        current
            .get()
            .map(|item| match item.state {
                DownloadState::Downloading => format!(
                    "{} \u{b7} {} ({}/{})",
                    item.manga_title, item.title, item.done, item.total
                ),
                _ => format!("Preparing {}\u{2026}", item.title),
            })
            .unwrap_or_default()
    });

    view! {
        <SidebarGroup>
            <SidebarMenu>
                <SidebarMenuItem>
                    <SidebarMenuButton
                        tooltip=label
                        class="cursor-pointer"
                        render=Callback::new(move |styled: StyledRender| {
                            view! {
                                <button
                                    type="button"
                                    node_ref=styled.node_ref
                                    aria-label=move || label.get()
                                    class=move || styled.class.get()
                                    on:click=move |_| open.set(true)
                                >
                                    <span class=move || {
                                        if active.get() > 0 { "animate-pulse" } else { "" }
                                    }>
                                        <Icon icon=DOWNLOAD_SIMPLE />
                                    </span>
                                    <span>"Downloads"</span>
                                </button>
                            }
                                .into_any()
                        })
                    />

                    <Show when=move || { active.get() > 0 }>
                        <SidebarMenuBadge>{move || active.get()}</SidebarMenuBadge>
                        // The badge is clipped away when the rail collapses, so
                        // the dot is what still says there is something running.
                        <span
                            aria-hidden="true"
                            class="pointer-events-none absolute top-1 right-1 hidden size-2 rounded-full bg-primary ring-2 ring-sidebar group-data-[collapsible=icon]:block"
                        />
                    </Show>
                </SidebarMenuItem>
            </SidebarMenu>

            <Show when=move || {
                active.get() > 0 && sidebar.is_open() && current.get().is_some()
            }>
                <button
                    type="button"
                    class="block w-full min-w-0 space-y-1 overflow-hidden px-2 pt-1 text-left"
                    on:click=move |_| open.set(true)
                >
                    <Progress value=Signal::derive(move || Some(percent.get())) />
                    <p class="truncate text-[10px] text-sidebar-foreground/60 tabular-nums">
                        {move || caption.get()}
                    </p>
                </button>
            </Show>

            <DownloadsDialog open=open />
        </SidebarGroup>
    }
}
