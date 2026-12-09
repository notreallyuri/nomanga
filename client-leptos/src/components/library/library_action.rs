use leptos::prelude::*;
use leptos::task::spawn_local;
use nocomponents::primitives::popover::use_popover;
use nocomponents::utils::types::Align;
use nomanga_core::data::manga::Manga;
use phosphor_leptos::{BOOKMARK_SIMPLE, CARET_DOWN, Icon, IconWeight};
use std::collections::HashSet;

use crate::components::library::visuals::category_icon;
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::checkbox::Checkbox;
use crate::components::nc::label::Label;
use crate::components::nc::popover::*;
use crate::services::library::{Library, categories_for_entry, set_entry_categories_now};
use crate::services::manga::{add_manga_to_library, is_in_library};

/// The membership check is its own signal rather than a lookup in the library
/// list: the list is filtered by whatever category the library page last had
/// selected, so a series can be saved and still be absent from it.
#[component]
pub fn LibraryAction(
    #[prop(into)] source_id: String,
    #[prop(into)] manga_id: String,
    manga: Manga,
    #[prop(into)] chapter_count: Signal<Option<i32>>,
) -> impl IntoView {
    let library = Library::expect();
    library.ensure_loaded();

    let entry = StoredValue::new((source_id, manga_id));
    let series = StoredValue::new(manga);
    let saved = RwSignal::new(None::<bool>);

    let recheck = move || {
        let (source_id, manga_id) = entry.get_value();
        spawn_local(async move {
            if let Ok(present) = is_in_library(&source_id, &manga_id).await {
                saved.set(Some(present));
            }
        });
    };

    recheck();

    let add = move || {
        let (source_id, _) = entry.get_value();
        let manga = series.get_value();
        let total = chapter_count.get_untracked();

        spawn_local(async move {
            match add_manga_to_library(&source_id, &manga, total).await {
                Ok(()) => {
                    saved.set(Some(true));
                    library.refresh_list();
                }
                Err(err) => library.error.set(Some(err)),
            }
        });
    };

    // Saving with categories picked up front. One task, in order: filing
    // waits on the membership row it hangs off, which two side-by-side calls
    // would race.
    let add_into = move |category_ids: Vec<String>| {
        let (source_id, manga_id) = entry.get_value();
        let manga = series.get_value();
        let total = chapter_count.get_untracked();

        spawn_local(async move {
            let result = match add_manga_to_library(&source_id, &manga, total).await {
                Ok(()) => set_entry_categories_now(&source_id, &manga_id, &category_ids).await,
                Err(err) => Err(err),
            };

            match result {
                Ok(()) => {
                    saved.try_set(Some(true));
                    library.refresh_list();
                    library.refresh_categories();
                }
                Err(err) => library.error.set(Some(err)),
            }
        });
    };

    let toggle = move |_| {
        if saved.get_untracked() == Some(true) {
            let (source_id, manga_id) = entry.get_value();
            library.remove(source_id, manga_id);
            saved.set(Some(false));
        } else {
            add();
        }
    };

    let in_library = Signal::derive(move || saved.get() == Some(true));
    let has_categories = Signal::derive(move || {
        library
            .categories
            .get()
            .is_some_and(|rows| !rows.is_empty())
    });

    view! {
        <div class="flex w-full gap-2">
            <Show
                when=move || in_library.get()
                fallback=move || {
                    view! {
                        <Button
                            class="flex-1"
                            variant=ButtonVariant::Outline
                            disabled=Signal::derive(move || saved.get().is_none())
                            on_click=Callback::new(toggle)
                        >
                            <Icon icon=BOOKMARK_SIMPLE />
                            "Add to library"
                        </Button>
                    }
                }
            >
                <Button
                    class="flex-1"
                    variant=ButtonVariant::Secondary
                    on_click=Callback::new(toggle)
                >
                    <Icon icon=BOOKMARK_SIMPLE weight=IconWeight::Fill />
                    "In library"
                </Button>
            </Show>

            <Show when=move || has_categories.get()>
                <CategoryPicker
                    entry=entry
                    saved=in_library
                    on_quick_add=Callback::new(move |_: ()| add())
                    on_add_into=Callback::new(add_into)
                />
            </Show>
        </div>
    }
}

#[component]
fn CategoryPicker(
    entry: StoredValue<(String, String)>,
    #[prop(into)] saved: Signal<bool>,
    on_quick_add: Callback<()>,
    on_add_into: Callback<Vec<String>>,
) -> impl IntoView {
    view! {
        <Popover>
            <PopoverTrigger
                size=ButtonSize::Icon
                variant=ButtonVariant::Outline
                attr:aria-label="Choose categories"
            >
                <Icon icon=CARET_DOWN />
            </PopoverTrigger>
            <PopoverPortal>
                <PopoverContent align=Align::End class="w-64 gap-3">
                    <PickerBody
                        entry=entry
                        saved=saved
                        on_quick_add=on_quick_add
                        on_add_into=on_add_into
                    />
                </PopoverContent>
            </PopoverPortal>
        </Popover>
    }
}

/// Lives inside the portal, which mounts it fresh on every open -- so the
/// checkboxes are seeded once, at creation, rather than watched into sync.
#[component]
fn PickerBody(
    entry: StoredValue<(String, String)>,
    #[prop(into)] saved: Signal<bool>,
    on_quick_add: Callback<()>,
    on_add_into: Callback<Vec<String>>,
) -> impl IntoView {
    let library = Library::expect();
    let ctx = use_popover();
    let selected = RwSignal::new(HashSet::<String>::new());
    let ready = RwSignal::new(false);

    if saved.get_untracked() {
        let (source_id, manga_id) = entry.get_value();
        spawn_local(async move {
            if let Ok(ids) = categories_for_entry(&source_id, &manga_id).await {
                selected.set(ids.into_iter().collect());
            }
            ready.set(true);
        });
    } else {
        let defaults = library
            .categories
            .get_untracked()
            .unwrap_or_default()
            .into_iter()
            .filter(|category| category.is_default)
            .map(|category| category.id)
            .collect();

        selected.set(defaults);
        ready.set(true);
    }

    let confirm = move |_| {
        let (source_id, manga_id) = entry.get_value();
        let ids = selected.get_untracked().into_iter().collect::<Vec<_>>();

        // The assignment is only meaningful once the entry exists, so a series
        // that is not saved yet is added first -- and the filing waits for it.
        if saved.get_untracked() {
            library.set_entry_categories(source_id, manga_id, ids);
        } else {
            on_add_into.run(ids);
        }

        ctx.close();
    };

    view! {
        <div>
            <p class="font-semibold text-xs uppercase">"Categories"</p>
            <Show when=move || !saved.get()>
                <p class="mt-0.5 text-muted-foreground text-xs">"Adds to your library too."</p>
            </Show>
        </div>

        <div class="-mx-1 max-h-64 space-y-0.5 overflow-y-auto px-1">
            {move || {
                if !ready.get() {
                    return ().into_any();
                }

                library
                    .categories
                    .get()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|category| {
                        let id = category.id.clone();
                        let checked = RwSignal::new(
                            selected.with_untracked(|set| set.contains(&id)),
                        );

                        Effect::new(move |_| {
                            let on = checked.get();
                            let id = id.clone();
                            selected
                                .update(|set| {
                                    if on {
                                        set.insert(id);
                                    } else {
                                        set.remove(&id);
                                    }
                                });
                        });

                        let icon = category_icon(category.icon.as_deref());
                        let color = category.color.clone().unwrap_or_default();

                        view! {
                            <Label class="flex cursor-pointer items-center gap-2.5 py-1.5 font-normal text-sm">
                                <Checkbox checked=checked />
                                {icon
                                    .map(|icon| {
                                        view! {
                                            <span style=format!("color: {color}")>
                                                <Icon icon=icon size="15px" weight=IconWeight::Fill />
                                            </span>
                                        }
                                    })}
                                <span class="truncate">{category.name.clone()}</span>
                            </Label>
                        }
                    })
                    .collect_view()
                    .into_any()
            }}
        </div>

        <div class="flex justify-between gap-2">
            <Show when=move || !saved.get()>
                <Button
                    size=ButtonSize::Sm
                    variant=ButtonVariant::Ghost
                    on_click=Callback::new(move |_| {
                        ctx.close();
                        on_quick_add.run(());
                    })
                >
                    "Skip"
                </Button>
            </Show>
            <Button
                class="ml-auto"
                size=ButtonSize::Sm
                disabled=Signal::derive(move || !ready.get())
                on_click=Callback::new(confirm)
            >
                {move || if saved.get() { "Save" } else { "Add" }}
            </Button>
        </div>
    }
}
