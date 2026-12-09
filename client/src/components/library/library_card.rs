use leptos::prelude::*;
use nomanga_dto::library::LibraryItem;
use phosphor_leptos::{CHECK_CIRCLE, FOLDER_SIMPLE, Icon, IconWeight, TRASH};
use std::sync::Arc;

use crate::components::manga::{MangaCard, UnreadBadge};
use crate::components::nc::context_menu::*;
use crate::services::settings::SettingsStore;

#[component]
pub fn LibraryCard(
    item: LibraryItem,
    #[prop(into)] selection_mode: Signal<bool>,
    #[prop(into)] selected: Signal<bool>,
    on_toggle_select: Callback<LibraryItem>,
    on_start_select: Callback<LibraryItem>,
    on_edit_categories: Callback<LibraryItem>,
    on_remove: Callback<LibraryItem>,
) -> impl IntoView {
    let appearance = SettingsStore::expect().appearance();
    let entry = StoredValue::new(item);

    let unread = Signal::derive(move || {
        entry.with_value(|item| (item.cached_total_chapters - item.read_chapters).max(0))
    });
    let show_badge = Signal::derive(move || appearance.get().show_unread_badge);

    let badge: ChildrenFn = Arc::new(move || {
        view! {
            <Show when=move || show_badge.get()>
                <UnreadBadge count=unread />
            </Show>
        }
        .into_any()
    });

    view! {
        <LibraryEntryMenu
            item=entry.get_value()
            on_start_select=on_start_select
            on_edit_categories=on_edit_categories
            on_remove=on_remove
        >
            <div class="relative">
                <MangaCard
                    source_id=entry.with_value(|item| item.source_id.clone())
                    manga_id=entry.with_value(|item| item.manga_id.clone())
                    title=entry.with_value(|item| item.title.clone())
                    cover_url=entry.with_value(|item| item.cover_url.clone())
                    badge=Some(badge.clone())
                />

                <Show when=move || selection_mode.get()>
                    <button
                        type="button"
                        aria-pressed=move || selected.get().to_string()
                        class=move || {
                            let state = if selected.get() {
                                " bg-primary/15 ring-2 ring-primary"
                            } else {
                                ""
                            };
                            format!(
                                "absolute inset-0 z-10 flex items-start justify-start rounded-none ring-inset{state}",
                            )
                        }
                        on:click=move |_| on_toggle_select.run(entry.get_value())
                    >
                        <span class=move || {
                            let state = if selected.get() {
                                "border-primary text-primary"
                            } else {
                                "border-muted-foreground/50 text-transparent"
                            };
                            format!(
                                "m-1.5 flex size-6 items-center justify-center rounded-full border-2 bg-background/80 backdrop-blur {state}",
                            )
                        }>
                            <Icon icon=CHECK_CIRCLE size="18px" weight=IconWeight::Fill />
                        </span>
                    </button>
                </Show>
            </div>
        </LibraryEntryMenu>
    }
}

#[component]
pub fn LibraryEntryMenu(
    item: LibraryItem,
    on_start_select: Callback<LibraryItem>,
    on_edit_categories: Callback<LibraryItem>,
    on_remove: Callback<LibraryItem>,
    children: ChildrenFn,
) -> impl IntoView {
    let entry = StoredValue::new(item);
    let children = StoredValue::new(children);

    view! {
        <ContextMenu>
            <ContextMenuTrigger>{children.with_value(|children| children())}</ContextMenuTrigger>

            <ContextMenuPortal>
                <ContextMenuContent>
                    <ContextMenuItem on_click=Callback::new(move |_| {
                        on_start_select.run(entry.get_value())
                    })>
                        <Icon icon=CHECK_CIRCLE />
                        "Select"
                    </ContextMenuItem>

                    <ContextMenuItem on_click=Callback::new(move |_| {
                        on_edit_categories.run(entry.get_value())
                    })>
                        <Icon icon=FOLDER_SIMPLE />
                        "Edit categories"
                    </ContextMenuItem>

                    <ContextMenuSeparator />

                    <ContextMenuItem
                        class="text-destructive"
                        on_click=Callback::new(move |_| on_remove.run(entry.get_value()))
                    >
                        <Icon icon=TRASH />
                        "Remove from library"
                    </ContextMenuItem>
                </ContextMenuContent>
            </ContextMenuPortal>
        </ContextMenu>
    }
}
