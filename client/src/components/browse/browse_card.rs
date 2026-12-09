use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_core::data::manga::MangaSimple;
use phosphor_leptos::{BOOKMARK_SIMPLE, CHECK, FOLDER_SIMPLE, Icon, IconWeight, PLUS};
use std::collections::HashSet;

use crate::components::library::visuals::category_icon;
use crate::components::manga::MangaCard;
use crate::components::nc::context_menu::*;
use crate::services::library::{Library, categories_for_entry, is_in_library};

/// A listing card with the two things a browse screen adds over the plain
/// cover: a save toggle in the corner, and the context menu that puts the entry
/// straight into a category.
#[component]
pub fn BrowseCard(
    source_id: String,
    item: MangaSimple,
    #[prop(default = Some(true))] compact_title: Option<bool>,
) -> impl IntoView {
    let library = Library::expect();
    library.ensure_loaded();

    let entry = StoredValue::new((source_id, item));
    let saved = RwSignal::new(false);

    // Membership is its own read rather than a lookup in the library list: the
    // list is filtered by whatever category the library page last had selected,
    // so a saved series can be absent from it.
    let recheck = move || {
        let (source_id, item) = entry.get_value();
        spawn_local(async move {
            if let Ok(present) = is_in_library(&source_id, &item.id).await {
                saved.set(present);
            }
        });
    };

    recheck();

    let add = move || {
        let (source_id, item) = entry.get_value();
        saved.set(true);
        library.add_listing(source_id, item);
    };

    let remove = move || {
        let (source_id, item) = entry.get_value();
        saved.set(false);
        library.remove(source_id, item.id);
    };

    let toggle = move |ev: leptos::ev::MouseEvent| {
        ev.prevent_default();
        ev.stop_propagation();

        if saved.get_untracked() {
            remove();
        } else {
            add();
        }
    };

    let label = Signal::derive(move || {
        if saved.get() {
            "Remove from library"
        } else {
            "Add to library"
        }
    });

    view! {
        <ContextMenu>
            <ContextMenuTrigger>
                <div class="group/card relative isolate">
                    <MangaCard
                        source_id=entry.with_value(|(source_id, _)| source_id.clone())
                        manga_id=entry.with_value(|(_, item)| item.id.clone())
                        title=entry.with_value(|(_, item)| item.title.clone())
                        cover_url=entry.with_value(|(_, item)| item.cover_url.clone())
                        compact_title=compact_title
                    />

                    <button
                        type="button"
                        aria-label=move || label.get()
                        aria-pressed=move || saved.get().to_string()
                        on:click=toggle
                        class=move || {
                            let state = if saved.get() {
                                "bg-primary text-primary-foreground opacity-100"
                            } else {
                                "bg-background/80 text-foreground opacity-0 hover:bg-background group-hover/card:opacity-100"
                            };
                            format!(
                                "absolute top-1.5 right-1.5 z-10 flex size-7 items-center justify-center rounded-full shadow-sm outline-none backdrop-blur transition-all focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-ring {state}",
                            )
                        }
                    >
                        <Show
                            when=move || saved.get()
                            fallback=|| {
                                view! { <Icon icon=PLUS size="14px" weight=IconWeight::Bold /> }
                            }
                        >
                            <Icon icon=CHECK size="14px" weight=IconWeight::Bold />
                        </Show>
                    </button>
                </div>
            </ContextMenuTrigger>

            <ContextMenuPortal>
                <ContextMenuContent>
                    <Show
                        when=move || saved.get()
                        fallback=move || {
                            view! {
                                <ContextMenuItem on_click=Callback::new(move |_| add())>
                                    <Icon icon=BOOKMARK_SIMPLE />
                                    "Add to library"
                                </ContextMenuItem>
                            }
                        }
                    >
                        <ContextMenuItem on_click=Callback::new(move |_| remove())>
                            <Icon icon=CHECK />
                            "In library"
                        </ContextMenuItem>
                    </Show>

                    <CategorySubmenu entry=entry saved=saved />
                </ContextMenuContent>
            </ContextMenuPortal>
        </ContextMenu>
    }
}

/// Assigning a category to an entry that is not saved yet adds it first --
/// membership is what the assignment hangs off.
#[component]
fn CategorySubmenu(
    entry: StoredValue<(String, MangaSimple)>,
    saved: RwSignal<bool>,
) -> impl IntoView {
    let library = Library::expect();

    let assigned = RwSignal::new(None::<HashSet<String>>);

    // Seeded once, at creation. The submenu is built fresh every time the menu
    // opens -- it lives inside the portal -- and a read that refollowed the
    // membership flag would race the write this component just made and lose.
    if saved.get_untracked() {
        let (source_id, item) = entry.get_value();
        spawn_local(async move {
            let ids = categories_for_entry(&source_id, &item.id)
                .await
                .unwrap_or_default();

            assigned.set(Some(ids.into_iter().collect()));
        });
    } else {
        assigned.set(Some(HashSet::new()));
    }

    let categories = Signal::derive(move || library.categories.get().unwrap_or_default());
    let ready = Signal::derive(move || assigned.get().is_some());

    let toggle = move |category_id: String, on: bool| {
        let mut next = assigned.get_untracked().unwrap_or_default();

        if on {
            next.insert(category_id);
        } else {
            next.remove(&category_id);
        }

        assigned.set(Some(next.clone()));

        let (source_id, item) = entry.get_value();
        let next: Vec<String> = next.into_iter().collect();

        if saved.get_untracked() {
            library.set_entry_categories(source_id, item.id, next);
            return;
        }

        saved.set(true);
        library.add_listing_with_categories(
            source_id,
            item,
            next,
            Some(Callback::new(move |_| {
                saved.try_set(false);
            })),
        );
    };

    view! {
        <Show when=move || !categories.get().is_empty()>
            <ContextMenuSeparator />
            <ContextMenuSub>
                <ContextMenuSubTrigger>
                    <span class="flex items-center gap-2">
                        <Icon icon=FOLDER_SIMPLE />
                        "Add to category"
                    </span>
                </ContextMenuSubTrigger>
                <ContextMenuSubContent>
                    {move || {
                        categories
                            .get()
                            .into_iter()
                            .map(|category| {
                                let id = category.id.clone();
                                let checked = RwSignal::new(false);
                                Effect::new({
                                    let id = id.clone();
                                    move |_| {
                                        checked.set(assigned.with(|set| {
                                            set.as_ref().is_some_and(|set| set.contains(&id))
                                        }));
                                    }
                                });
                                let icon = category_icon(category.icon.as_deref());
                                let color = category.color.clone().unwrap_or_default();

                                view! {
                                    <ContextMenuCheckboxItem
                                        checked=checked
                                        disabled=Signal::derive(move || !ready.get())
                                        on_checked_change=Callback::new(move |on: bool| toggle(
                                            id.clone(),
                                            on,
                                        ))
                                    >
                                        {icon
                                            .map(|icon| {
                                                view! {
                                                    <span style=format!("color: {color}")>
                                                        <Icon icon=icon size="15px" weight=IconWeight::Fill />
                                                    </span>
                                                }
                                            })}
                                        <span class="truncate">{category.name.clone()}</span>
                                    </ContextMenuCheckboxItem>
                                }
                            })
                            .collect_view()
                    }}
                </ContextMenuSubContent>
            </ContextMenuSub>
        </Show>
    }
}
