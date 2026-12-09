use leptos::prelude::*;
use nocomponents::primitives::sidebar::use_sidebar;
use nocomponents::utils::types::StyledRender;
use phosphor_leptos::{ARROW_CLOCKWISE, Icon, IconWeight, SPARKLE};

use crate::components::nav::updates_dialog::{LogEntry, UpdatesDialog};
use crate::components::nc::progress::Progress;
use crate::components::nc::sidebar::*;
use crate::services::library::Library;

#[component]
pub fn NavUpdates() -> impl IntoView {
    let library = Library::expect();
    let sidebar = use_sidebar();
    let open = RwSignal::new(false);

    let running =
        Signal::derive(move || library.refreshing.get() || library.progress.get().is_some());
    let count = Signal::derive(move || library.updates.get().unwrap_or_default().len());

    // Progress reports only the series in hand, so the ones already checked are
    // kept here or they are gone. A run that starts over clears what the last
    // one left behind.
    let log = RwSignal::new(Vec::<LogEntry>::new());

    Effect::new(move |idle: Option<bool>| {
        let Some(progress) = library.progress.get() else {
            return true;
        };

        let fresh = idle.unwrap_or(true);
        log.update(|log| {
            if fresh {
                log.clear();
            }

            let entry = LogEntry {
                done: progress.done,
                title: progress.current_title.clone(),
            };

            if log.last() != Some(&entry) {
                log.push(entry);
            }
        });

        false
    });

    let label = Signal::derive(move || {
        if running.get() {
            return "Checking\u{2026}".to_owned();
        }

        let count = count.get();
        if count == 0 {
            return "Check for updates".to_owned();
        }

        let plural = if count == 1 { "" } else { "s" };
        format!("{count} update{plural}")
    });

    let caption = Signal::derive(move || {
        library
            .progress
            .get()
            .map(|progress| {
                let title = if progress.current_title.is_empty() {
                    "Finishing\u{2026}".to_owned()
                } else {
                    progress.current_title
                };
                format!("{title} ({}/{})", progress.done, progress.total)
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
                                    {move || {
                                        if running.get() {
                                            view! {
                                                <span class="animate-spin">
                                                    <Icon icon=ARROW_CLOCKWISE />
                                                </span>
                                            }
                                                .into_any()
                                        } else if count.get() > 0 {
                                            view! { <Icon icon=SPARKLE weight=IconWeight::Fill /> }
                                                .into_any()
                                        } else {
                                            view! { <Icon icon=ARROW_CLOCKWISE /> }.into_any()
                                        }
                                    }} <span>{move || label.get()}</span>
                                </button>
                            }
                                .into_any()
                        })
                    />

                    <Show when=move || { count.get() > 0 && !running.get() }>
                        <SidebarMenuBadge>{move || count.get()}</SidebarMenuBadge>
                    </Show>
                </SidebarMenuItem>
            </SidebarMenu>

            <Show when=move || {
                running.get() && sidebar.is_open() && library.progress.get().is_some()
            }>
                <button
                    type="button"
                    class="block w-full min-w-0 space-y-1 overflow-hidden px-2 pt-1 text-left"
                    on:click=move |_| open.set(true)
                >
                    <Progress value=Signal::derive(move || {
                        Some(f64::from(library.percent().get()))
                    }) />
                    <p class="truncate text-[10px] text-sidebar-foreground/60 tabular-nums">
                        {move || caption.get()}
                    </p>
                </button>
            </Show>

            <UpdatesDialog open=open log=log />
        </SidebarGroup>
    }
}
