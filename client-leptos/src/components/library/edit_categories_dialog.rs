use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_dto::library::LibraryItem;
use std::collections::HashSet;

use crate::components::nc::button::{Button, ButtonVariant};
use crate::components::nc::checkbox::Checkbox;
use crate::components::nc::dialog::*;
use crate::components::nc::label::Label;
use crate::components::nc::skeleton::Skeleton;
use crate::services::library::{Library, categories_for_entry};

/// `item` is both the payload and the open state: `Some` opens the dialog on
/// that entry, and closing writes `None` back.
#[component]
pub fn EditCategoriesDialog(item: RwSignal<Option<LibraryItem>>) -> impl IntoView {
    let open = RwSignal::new(false);

    // Both writes are guarded: `set` notifies even when the value is unchanged,
    // so an unguarded pair of mirrored effects drives itself forever.
    Effect::new(move |_| {
        let next = item.with(Option::is_some);
        if open.get_untracked() != next {
            open.set(next);
        }
    });
    Effect::new(move |_| {
        if !open.get() && item.with_untracked(Option::is_some) {
            item.set(None);
        }
    });

    view! {
        <Dialog open=open>
            <DialogPortal>
                {move || {
                    item.get()
                        .map(|item| view! { <Body item=item open=open /> })
                }}
            </DialogPortal>
        </Dialog>
    }
}

#[component]
fn Body(item: LibraryItem, open: RwSignal<bool>) -> impl IntoView {
    let library = Library::expect();
    library.ensure_loaded();

    let entry = StoredValue::new(item);
    let assigned = RwSignal::new(None::<Vec<String>>);
    let selected = RwSignal::new(HashSet::<String>::new());

    let (source_id, manga_id) =
        entry.with_value(|item| (item.source_id.clone(), item.manga_id.clone()));

    spawn_local(async move {
        if let Ok(ids) = categories_for_entry(&source_id, &manga_id).await {
            selected.set(ids.iter().cloned().collect());
            assigned.set(Some(ids));
        }
    });

    let save = move || {
        let ids = selected.get_untracked().into_iter().collect::<Vec<_>>();
        let (source_id, manga_id) =
            entry.with_value(|item| (item.source_id.clone(), item.manga_id.clone()));

        library.set_entry_categories(source_id, manga_id, ids);
        open.set(false);
    };

    view! {
        <DialogHeader>
            <DialogTitle>"Edit categories"</DialogTitle>
            <DialogDescription class="line-clamp-1">
                {entry.with_value(|item| item.title.clone())}
            </DialogDescription>
        </DialogHeader>

        {move || {
            let categories = library.categories.get();

            // The list is only rendered once the assignment is known, so each
            // checkbox starts on its real value and never has to be corrected.
            let (Some(categories), Some(assigned)) = (categories, assigned.get()) else {
                return view! { <Skeleton class="h-24" /> }.into_any();
            };

            if categories.is_empty() {
                return view! {
                    <p class="text-muted-foreground text-sm">
                        "No categories yet. Create one from \u{201c}Manage categories\u{201d}."
                    </p>
                }
                    .into_any();
            }

            view! {
                <div class="max-h-72 space-y-1 overflow-y-auto">
                    {categories
                        .into_iter()
                        .map(|category| {
                            let id = category.id.clone();
                            let checked = RwSignal::new(assigned.contains(&id));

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

                            view! {
                                <Label class="flex cursor-pointer items-center gap-3 py-1.5 font-normal text-sm">
                                    <Checkbox checked=checked />
                                    {category.name}
                                </Label>
                            }
                        })
                        .collect_view()}
                </div>
            }
                .into_any()
        }}

        <DialogFooter>
            <Button variant=ButtonVariant::Ghost on_click=Callback::new(move |_| open.set(false))>
                "Cancel"
            </Button>
            <Button
                disabled=Signal::derive(move || assigned.with(Option::is_none))
                on_click=Callback::new(move |_| save())
            >
                "Save"
            </Button>
        </DialogFooter>
    }
}
