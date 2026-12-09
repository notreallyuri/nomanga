use leptos::prelude::*;
use nocomponents::cn;
use nomanga_dto::library::LibraryItem;
use phosphor_leptos::{CHECK_CIRCLE, IMAGE_BROKEN, Icon, IconWeight};
use std::collections::HashSet;
use std::sync::Arc;

use crate::components::library::library_card::LibraryEntryMenu;
use crate::components::manga::UnreadBadge;
use crate::routes::paths::manga_path;
use crate::services::image::source_image_url;
use crate::services::settings::SettingsStore;

fn key_of(source_id: &str, manga_id: &str) -> String {
    format!("{}/{}", source_id, manga_id)
}

#[component]
pub fn LibraryList(
    #[prop(into)] items: Signal<Vec<LibraryItem>>,
    #[prop(into)] selection_mode: Signal<bool>,
    #[prop(into)] selected: Signal<HashSet<String>>,
    on_toggle_select: Callback<LibraryItem>,
    on_start_select: Callback<LibraryItem>,
    on_edit_categories: Callback<LibraryItem>,
    on_remove: Callback<LibraryItem>,
) -> impl IntoView {
    view! {
        <div class="flex flex-col divide-y divide-border/60 border-y">
            <For
                each=move || items.get()
                key=|item| key_of(&item.source_id, &item.manga_id)
                children=move |item| {
                    let key = key_of(&item.source_id, &item.manga_id);
                    let is_selected = Memo::new(move |_| selected.with(|set| set.contains(&key)));

                    view! {
                        <LibraryRow
                            item=item
                            selection_mode=selection_mode
                            is_selected=is_selected
                            on_toggle_select=on_toggle_select
                            on_start_select=on_start_select
                            on_edit_categories=on_edit_categories
                            on_remove=on_remove
                        />
                    }
                }
            />
        </div>
    }
}

#[component]
pub fn LibraryRow(
    item: LibraryItem,
    #[prop(into)] selection_mode: Signal<bool>,
    #[prop(into)] is_selected: Signal<bool>,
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

    let body: ChildrenFn = Arc::new(move || {
        view! {
            <Show when=move || selection_mode.get()>
                <span class=Signal::derive(move || {
                    cn!(
                        "flex size-5 shrink-0 items-center justify-center rounded-full border-2",
                        if is_selected.get() {
                            "border-primary text-primary"
                        } else {
                            "border-muted-foreground/50 text-transparent"
                        },
                    )
                })>
                    <Icon icon=CHECK_CIRCLE size="16px" weight=IconWeight::Fill />
                </span>
            </Show>

            <Thumb
                url=entry
                    .with_value(|item| source_image_url(&item.source_id, &item.cover_url, true))
                title=entry.with_value(|item| item.title.clone())
            />

            <div class="min-w-0 flex-1">
                <p class="truncate font-medium text-sm">
                    {entry.with_value(|item| item.title.clone())}
                </p>
                <p class="text-muted-foreground text-xs tabular-nums">
                    {entry
                        .with_value(|item| {
                            if item.cached_total_chapters > 0 {
                                format!(
                                    "{}/{} read",
                                    item.read_chapters,
                                    item.cached_total_chapters,
                                )
                            } else {
                                "—".to_owned()
                            }
                        })}
                </p>
            </div>

            <Show when=move || show_badge.get()>
                <UnreadBadge count=unread />
            </Show>
        }
        .into_any()
    });
    let body = StoredValue::new(body);

    let row: ChildrenFn = Arc::new(move || {
        view! {
            <Show
                when=move || selection_mode.get()
                fallback=move || {
                    let href = entry
                        .with_value(|item| manga_path(&item.source_id, &item.manga_id));

                    view! {
                        <a
                            class="flex items-center gap-3 px-2 py-2 transition-colors hover:bg-muted/50"
                            href=href
                        >
                            {body.with_value(|body| body())}
                        </a>
                    }
                }
            >
                <button
                    type="button"
                    aria-pressed=move || is_selected.get().to_string()
                    class=Signal::derive(move || {
                        cn!(
                            "flex w-full items-center gap-3 px-2 py-2 text-left transition-colors hover:bg-muted/50",
                            if is_selected.get() { "bg-primary/10" } else { "" },
                        )
                    })
                    on:click=move |_| on_toggle_select.run(entry.get_value())
                >
                    {body.with_value(|body| body())}
                </button>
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
            children=row
        />
    }
}

#[component]
fn Thumb(url: String, title: String) -> impl IntoView {
    let failed = RwSignal::new(url.is_empty());

    view! {
        <div class="relative h-14 w-10 shrink-0 overflow-hidden rounded-sm bg-muted">
            <Show
                when=move || failed.get()
                fallback=move || {
                    view! {
                        <img
                            alt=""
                            class="h-full w-full object-cover"
                            decoding="async"
                            loading="lazy"
                            on:error=move |_| failed.set(true)
                            src=url.clone()
                            title=title.clone()
                        />
                    }
                }
            >
                <div class="flex h-full w-full items-center justify-center">
                    <Icon icon=IMAGE_BROKEN size="16px" attr:class="text-muted-foreground" />
                </div>
            </Show>
        </div>
    }
}
