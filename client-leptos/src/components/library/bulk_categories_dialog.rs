use leptos::prelude::*;
use leptos::task::spawn_local;
use nocomponents::cn;
use nomanga_dto::library::{CategoryCount, EntryRef, LibraryItem};
use phosphor_leptos::{Icon, IconWeight, MINUS, PLUS};
use std::collections::BTreeMap;

use crate::components::library::visuals::category_icon;
use crate::components::nc::button::{Button, ButtonVariant};
use crate::components::nc::dialog::*;
use crate::services::library::{Library, bulk_category_counts};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Add,
    Remove,
}

#[component]
pub fn BulkCategoriesDialog(
    items: Signal<Vec<LibraryItem>>,
    open: RwSignal<bool>,
    on_applied: Callback<()>,
) -> impl IntoView {
    view! {
        <Dialog open=open>
            <DialogPortal>
                {move || {
                    let items = items.get();

                    (open.get() && !items.is_empty())
                        .then(|| {
                            view! { <Body items=items open=open on_applied=on_applied /> }
                        })
                }}
            </DialogPortal>
        </Dialog>
    }
}

#[component]
fn Body(items: Vec<LibraryItem>, open: RwSignal<bool>, on_applied: Callback<()>) -> impl IntoView {
    let library = Library::expect();
    library.ensure_loaded();

    let total = items.len();
    let entries = items
        .iter()
        .map(|item| EntryRef {
            source_id: item.source_id.clone(),
            manga_id: item.manga_id.clone(),
        })
        .collect::<Vec<_>>();
    let entries = StoredValue::new(entries);

    let counts = RwSignal::new(Vec::<CategoryCount>::new());
    spawn_local(async move {
        if let Ok(rows) = bulk_category_counts(entries.get_value()).await {
            counts.set(rows);
        }
    });

    // Ordered so the two lists handed to the command are stable.
    let actions = RwSignal::new(BTreeMap::<String, Action>::new());

    // Three states rather than a checkbox: a category most of the selection is
    // already in has no sensible on/off, so "leave alone" has to be sayable.
    let cycle = move |category_id: String| {
        actions.update(|map| match map.get(&category_id) {
            None => {
                map.insert(category_id, Action::Add);
            }
            Some(Action::Add) => {
                map.insert(category_id, Action::Remove);
            }
            Some(Action::Remove) => {
                map.remove(&category_id);
            }
        });
    };

    let split = move || {
        let map = actions.get();
        let add = map
            .iter()
            .filter(|(_, a)| **a == Action::Add)
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>();
        let remove = map
            .iter()
            .filter(|(_, a)| **a == Action::Remove)
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>();

        (add, remove)
    };

    let dirty = Signal::derive(move || !actions.with(BTreeMap::is_empty));

    let submit = move || {
        let (add, remove) = split();
        library.bulk_update_categories(entries.get_value(), add, remove);
        library.notice.set(Some(format!("Updated {total} series")));

        on_applied.run(());
        open.set(false);
    };

    view! {
        <DialogHeader>
            <DialogTitle>"Manage categories"</DialogTitle>
            <DialogDescription>
                {format!("Changes apply to all {total} selected series.")}
            </DialogDescription>
        </DialogHeader>

        {move || {
            let categories = library.categories.get().unwrap_or_default();

            if categories.is_empty() {
                return view! {
                    <p class="text-muted-foreground text-sm">
                        "No categories yet. Create one from \u{201c}Manage categories\u{201d}."
                    </p>
                }
                    .into_any();
            }

            view! {
                <div class="-mx-1 max-h-80 space-y-0.5 overflow-y-auto px-1">
                    {categories
                        .into_iter()
                        .map(|category| {
                            let id = category.id.clone();
                            let action = Signal::derive({
                                let id = id.clone();
                                move || actions.with(|map| map.get(&id).copied())
                            });
                            let in_count = Signal::derive({
                                let id = id.clone();
                                move || {
                                    counts
                                        .with(|rows| {
                                            rows.iter()
                                                .find(|c| c.category_id == id)
                                                .map_or(0, |c| c.count)
                                        })
                                }
                            });
                            let icon = category_icon(category.icon.as_deref());
                            let color = category.color.clone();

                            view! {
                                <button
                                    type="button"
                                    class="flex w-full items-center gap-2.5 rounded-md py-1.5 pr-1 pl-1 text-left text-sm hover:bg-accent"
                                    on:click=move |_| cycle(id.clone())
                                >
                                    {icon
                                        .map(|icon| {
                                            view! {
                                                <span style=color
                                                    .map(|c| format!("color:{c}"))
                                                    .unwrap_or_default()>
                                                    <Icon
                                                        icon=icon
                                                        size="16px"
                                                        weight=IconWeight::Fill
                                                    />
                                                </span>
                                            }
                                        })}
                                    <span class="flex-1 truncate">{category.name}</span>

                                    <span class="shrink-0 text-muted-foreground text-xs tabular-nums">
                                        {move || format!("{}/{total}", in_count.get())}
                                    </span>

                                    <ActionPill action=action />
                                </button>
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
                disabled=Signal::derive(move || !dirty.get())
                on_click=Callback::new(move |_| submit())
            >
                "Apply"
            </Button>
        </DialogFooter>
    }
}

#[component]
fn ActionPill(action: Signal<Option<Action>>) -> impl IntoView {
    view! {
        <span class=move || {
            cn!(
                "inline-flex w-20 shrink-0 items-center justify-center gap-1 rounded-full border px-2 py-1 text-xs",
                match action.get() {
                    None => "border-border text-muted-foreground",
                    Some(Action::Add) => "border-primary bg-primary text-primary-foreground",
                    Some(Action::Remove) => "border-destructive bg-destructive/10 text-destructive",
                },
            )
        }>
            {move || match action.get() {
                Some(Action::Add) => {
                    view! {
                        <Icon icon=PLUS size="11px" weight=IconWeight::Bold />
                        "Add"
                    }
                        .into_any()
                }
                Some(Action::Remove) => {
                    view! {
                        <Icon icon=MINUS size="11px" weight=IconWeight::Bold />
                        "Remove"
                    }
                        .into_any()
                }
                None => view! { "Leave" }.into_any(),
            }}
        </span>
    }
}
