use leptos::prelude::*;
use nocomponents::cn;
use nomanga_dto::library::{Category, CategoryOptions, CategorySort};
use phosphor_leptos::{
    BELL_SLASH, CHECK, EYE_SLASH, Icon, IconWeight, LOCK_KEY, PENCIL_SIMPLE, PLUS,
    SLIDERS_HORIZONTAL, STAR, TRASH, X,
};

use nocomponents::utils::types::Align;

use crate::components::library::visuals::{CATEGORY_COLORS, CATEGORY_ICONS, category_icon};
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::dialog::*;
use crate::components::nc::input::Input;
use crate::components::nc::label::Label;
use crate::components::nc::popover::*;
use crate::components::nc::select::*;
use crate::components::nc::sortable::{
    Sortable, SortableHandle, SortableItem, SortableItemVariant, SortableMove, apply_move,
};
use crate::components::nc::switch::Switch;
use crate::services::debug::LibraryLock;
use crate::services::library::Library;

const SORT_MODES: [(CategorySort, &str, &str); 3] = [
    (CategorySort::Added, "added", "Recently added"),
    (CategorySort::Title, "title", "Title (A\u{2013}Z)"),
    (CategorySort::Unread, "unread", "Most unread"),
];

fn sort_items() -> Vec<(String, String)> {
    SORT_MODES
        .iter()
        .map(|(_, value, label)| ((*value).to_owned(), (*label).to_owned()))
        .collect()
}

fn sort_value(mode: CategorySort) -> &'static str {
    SORT_MODES
        .iter()
        .find(|(candidate, _, _)| *candidate == mode)
        .map_or("added", |(_, value, _)| *value)
}

fn sort_from(value: &str) -> CategorySort {
    SORT_MODES
        .iter()
        .find(|(_, candidate, _)| *candidate == value)
        .map_or(CategorySort::Added, |(mode, _, _)| *mode)
}

fn options_of(category: &Category) -> CategoryOptions {
    CategoryOptions {
        hidden: category.hidden,
        locked: category.locked,
        is_default: category.is_default,
        skip_updates: category.skip_updates,
        sort_mode: category.sort_mode,
        color: category.color.clone(),
        icon: category.icon.clone(),
    }
}

/// Every option write sends the *whole* record, so the other fields have to be
/// read back from the store at the moment of the write. Building them from a
/// snapshot captured when the row rendered makes each toggle revert the one
/// before it.
fn apply(library: Library, id: &str, patch: impl FnOnce(&mut CategoryOptions)) {
    let Some(category) = live_category(library, id).get_untracked() else {
        return;
    };

    let mut options = options_of(&category);
    patch(&mut options);

    library.update_category_options(id.to_owned(), options);
}

/// The row is keyed by id in a `For`, so its children are never handed a fresh
/// `Category` after a write — everything the row shows reads through here.
fn live_category(library: Library, id: &str) -> Signal<Option<Category>> {
    let id = StoredValue::new(id.to_owned());

    Signal::derive(move || {
        library
            .categories
            .get()
            .unwrap_or_default()
            .into_iter()
            .find(|category| id.with_value(|id| category.id == *id))
    })
}

/// A `Switch` binds to an `RwSignal`, but the stored category is the source of
/// truth. Follows it down, reports flips back up, and guards both writes so the
/// pair cannot drive itself.
fn bound_toggle(current: Signal<bool>, on_change: impl Fn(bool) + 'static) -> RwSignal<bool> {
    let local = RwSignal::new(current.get_untracked());

    Effect::new(move |_| {
        let next = current.get();
        if local.get_untracked() != next {
            local.set(next);
        }
    });

    Effect::new(move |previous: Option<bool>| {
        let next = local.get();
        if previous.is_some_and(|previous| previous != next) && current.get_untracked() != next {
            on_change(next);
        }
        next
    });

    local
}

#[component]
pub fn ManageCategoriesDialog(open: RwSignal<bool>) -> impl IntoView {
    let library = Library::expect();
    library.ensure_loaded();

    let ids = Signal::derive(move || {
        library
            .categories
            .get()
            .unwrap_or_default()
            .into_iter()
            .map(|category| category.id)
            .collect::<Vec<_>>()
    });

    let on_move = Callback::new(move |mv: SortableMove| {
        let mut next = ids.get_untracked();
        apply_move(&mut next, &mv, |id| id.clone());
        library.reorder_categories(next);
    });

    let rows = Signal::derive(move || library.categories.get().unwrap_or_default());

    view! {
        <Dialog open=open>
            <DialogPortal>
                <DialogHeader>
                    <DialogTitle>"Manage categories"</DialogTitle>
                    <DialogDescription>
                        "Group your library into shelves. Drag to set the tab order."
                    </DialogDescription>
                </DialogHeader>

                <div class="space-y-1">
                    <Show when=move || rows.with(Vec::is_empty)>
                        <p class="py-2 text-muted-foreground text-sm">"No categories yet."</p>
                    </Show>

                    <Sortable label="Categories" class="gap-1" on_move=on_move>
                        <For
                            each=move || rows.get()
                            key=|category| category.id.clone()
                            children=move |category| {
                                view! { <CategoryRow id=category.id /> }
                            }
                        />
                    </Sortable>
                </div>

                <CreateRow />
            </DialogPortal>
        </Dialog>
    }
}

#[component]
fn CategoryRow(id: String) -> impl IntoView {
    let library = Library::expect();
    let entry = StoredValue::new(id);
    let live = live_category(library, &entry.get_value());

    let name = Signal::derive(move || live.get().map(|c| c.name).unwrap_or_default());
    let flag = move |read: fn(&Category) -> bool| {
        Signal::derive(move || live.get().is_some_and(|c| read(&c)))
    };
    let is_default = flag(|c| c.is_default);
    let is_hidden = flag(|c| c.hidden);
    let is_locked = flag(|c| c.locked);
    let skips_updates = flag(|c| c.skip_updates);

    let editing = RwSignal::new(false);
    let draft = RwSignal::new(name.get_untracked());

    let reset = move || {
        editing.set(false);
        draft.set(name.get_untracked());
    };

    let commit = move || {
        let next = draft.get_untracked().trim().to_owned();

        if next.is_empty() || next == name.get_untracked() {
            reset();
            return;
        }

        library.rename_category(entry.get_value(), next);
        editing.set(false);
    };

    view! {
        <SortableItem
            value=entry.get_value()
            label=name
            disabled=editing
            variant=SortableItemVariant::Plain
            class="gap-1.5 p-0 hover:bg-transparent"
        >
            <Show
                when=move || editing.get()
                fallback=move || {
                    view! {
                        <div class="flex w-full items-center gap-1.5">
                            <SortableHandle
                                label=Signal::derive(move || {
                                    format!("Drag to reorder {}", name.get())
                                })
                                class="size-7 hover:bg-transparent"
                            />

                            <CategoryBadge category=live />
                            <span class="flex-1 truncate text-sm">{move || name.get()}</span>

                            <Show when=move || is_default.get()>
                                <span class="shrink-0 text-muted-foreground">
                                    <Icon icon=STAR size="14px" weight=IconWeight::Fill />
                                </span>
                            </Show>
                            <Show when=move || is_hidden.get()>
                                <span class="shrink-0 text-muted-foreground">
                                    <Icon icon=EYE_SLASH size="14px" />
                                </span>
                            </Show>
                            <Show when=move || is_locked.get()>
                                <span class="shrink-0 text-muted-foreground">
                                    <Icon icon=LOCK_KEY size="14px" />
                                </span>
                            </Show>
                            <Show when=move || skips_updates.get()>
                                <span class="shrink-0 text-muted-foreground">
                                    <Icon icon=BELL_SLASH size="14px" />
                                </span>
                            </Show>

                            <CategoryOptionsPopover id=entry.get_value() />

                            <Button
                                size=ButtonSize::IconSm
                                variant=ButtonVariant::Ghost
                                on_click=Callback::new(move |_| editing.set(true))
                            >
                                <Icon icon=PENCIL_SIMPLE />
                            </Button>
                            <Button
                                class="text-destructive"
                                size=ButtonSize::IconSm
                                variant=ButtonVariant::Ghost
                                on_click=Callback::new(move |_| {
                                    library.delete_category(entry.get_value())
                                })
                            >
                                <Icon icon=TRASH />
                            </Button>
                        </div>
                    }
                }
            >
                <div class="flex w-full items-center gap-1.5">
                    <Input
                        class="h-8"
                        model=draft
                        attr:autofocus=true
                        attr:aria-label=move || format!("Rename {}", name.get())
                        on:keydown=move |ev: leptos::ev::KeyboardEvent| {
                            match ev.key().as_str() {
                                "Enter" => commit(),
                                "Escape" => reset(),
                                _ => {}
                            }
                        }
                    />
                    <Button
                        size=ButtonSize::IconSm
                        variant=ButtonVariant::Ghost
                        on_click=Callback::new(move |_| commit())
                    >
                        <Icon icon=CHECK />
                    </Button>
                    <Button
                        size=ButtonSize::IconSm
                        variant=ButtonVariant::Ghost
                        on_click=Callback::new(move |_| reset())
                    >
                        <Icon icon=X />
                    </Button>
                </div>
            </Show>
        </SortableItem>
    }
}

#[component]
fn CategoryBadge(category: Signal<Option<Category>>) -> impl IntoView {
    move || {
        let category = category.get()?;
        let icon = category_icon(category.icon.as_deref());
        let color = category.color;

        Some(match (icon, color) {
            (Some(icon), color) => view! {
                <span
                    class="shrink-0"
                    style=color.map(|c| format!("color:{c}")).unwrap_or_default()
                >
                    <Icon icon=icon size="16px" weight=IconWeight::Fill />
                </span>
            }
            .into_any(),
            (None, Some(color)) => view! { <span class="size-2.5 shrink-0 rounded-full" style=format!("background-color:{color}") /> }
            .into_any(),
            (None, None) => ().into_any(),
        })
    }
}

#[component]
fn CategoryOptionsPopover(id: String) -> impl IntoView {
    let library = Library::expect();
    let lock = LibraryLock::expect();
    lock.ensure_loaded();

    let entry = StoredValue::new(id);
    let live = live_category(library, &entry.get_value());

    let has_password = Signal::derive(move || lock.is_set.get().unwrap_or(false));
    let flag = move |read: fn(&Category) -> bool| {
        Signal::derive(move || live.get().is_some_and(|c| read(&c)))
    };

    let current_color = Signal::derive(move || live.get().and_then(|c| c.color));
    let current_icon = Signal::derive(move || live.get().and_then(|c| c.icon));

    let hidden = bound_toggle(flag(|c| c.hidden), move |on| {
        apply(library, &entry.get_value(), |options| options.hidden = on);
    });
    let locked = bound_toggle(flag(|c| c.locked), move |on| {
        apply(library, &entry.get_value(), |options| options.locked = on);
    });
    let is_default = bound_toggle(flag(|c| c.is_default), move |on| {
        apply(library, &entry.get_value(), |options| {
            options.is_default = on
        });
    });
    let skip_updates = bound_toggle(flag(|c| c.skip_updates), move |on| {
        apply(library, &entry.get_value(), |options| {
            options.skip_updates = on
        });
    });

    let current_sort =
        Signal::derive(move || live.get().map(|c| sort_value(c.sort_mode).to_owned()));
    let sort = RwSignal::new(current_sort.get_untracked());

    Effect::new(move |_| {
        let next = current_sort.get();
        if next.is_some() && sort.get_untracked() != next {
            sort.set(next);
        }
    });

    Effect::new(move |previous: Option<Option<String>>| {
        let current = sort.get();

        if let (Some(previous), Some(value)) = (previous, current.clone()) {
            if previous.as_deref() != Some(value.as_str())
                && current_sort.get_untracked().as_deref() != Some(value.as_str())
            {
                apply(library, &entry.get_value(), |options| {
                    options.sort_mode = sort_from(&value)
                });
            }
        }

        current
    });

    view! {
        <Popover>
            <PopoverTrigger size=ButtonSize::IconSm variant=ButtonVariant::Ghost>
                <Icon icon=SLIDERS_HORIZONTAL />
            </PopoverTrigger>

            <PopoverPortal>
                <PopoverContent
                    align=Align::End
                    class="max-h-[min(28rem,70vh)] w-72 gap-4 overflow-y-auto p-2"
                    padded=false
                >
                    <OptionRow
                        title="Private"
                        hint="Hide its contents from the All tab."
                        checked=hidden
                    />

                    <div class="flex items-center justify-between gap-4">
                        <Label class="flex flex-col gap-0.5">
                            <span class="mr-auto">"Locked"</span>
                            <span class="font-normal text-muted-foreground text-xs">
                                {move || {
                                    if has_password.get() {
                                        "Ask for the library password before opening it."
                                    } else {
                                        "Set a library password in Settings \u{2192} System first."
                                    }
                                }}
                            </span>
                        </Label>
                        <Switch
                            checked=locked
                            disabled=Signal::derive(move || !has_password.get())
                        />
                    </div>

                    <OptionRow
                        title="Default"
                        hint="New additions join this category."
                        checked=is_default
                    />
                    <OptionRow
                        title="Skip updates"
                        hint="Leave its series out of update checks, unless they are also in a category that is not skipped."
                        checked=skip_updates
                    />

                    <div class="flex flex-col gap-1.5">
                        <Label>"Sort by"</Label>
                        <Select value=sort items=sort_items()>
                            <SelectTrigger class="w-full">
                                <SelectValue placeholder="Sort by" />
                            </SelectTrigger>
                            <SelectPortal>
                                <SelectContent>
                                    {SORT_MODES
                                        .iter()
                                        .map(|(_, value, label)| {
                                            view! { <SelectItem value=*value>{*label}</SelectItem> }
                                        })
                                        .collect_view()}
                                </SelectContent>
                            </SelectPortal>
                        </Select>
                    </div>

                    <div class="flex flex-col gap-1.5">
                        <Label>"Accent colour"</Label>
                        <div class="flex flex-wrap gap-1.5">
                            <button
                                type="button"
                                aria-label="No colour"
                                class=move || {
                                    cn!(
                                        "flex size-6 items-center justify-center rounded-full border border-input text-muted-foreground",
                                        if current_color.get().is_none() {
                                            "ring-2 ring-ring ring-offset-1"
                                        } else {
                                            ""
                                        },
                                    )
                                }
                                on:click=move |_| {
                                    apply(library, &entry.get_value(), |o| o.color = None)
                                }
                            >
                                <Icon icon=X size="12px" />
                            </button>

                            {CATEGORY_COLORS
                                .iter()
                                .map(|color| {
                                    let color = *color;
                                    view! {
                                        <button
                                            type="button"
                                            aria-label=color
                                            style=format!("background-color:{color}")
                                            class=move || {
                                                cn!(
                                                    "size-6 rounded-full",
                                                    if current_color.get().as_deref() == Some(color) {
                                                        "ring-2 ring-ring ring-offset-1"
                                                    } else {
                                                        ""
                                                    },
                                                )
                                            }
                                            on:click=move |_| {
                                                apply(
                                                    library,
                                                    &entry.get_value(),
                                                    |o| o.color = Some(color.to_owned()),
                                                )
                                            }
                                        />
                                    }
                                })
                                .collect_view()}
                        </div>
                    </div>

                    <div class="flex flex-col gap-1.5">
                        <Label>"Icon"</Label>
                        <div class="flex flex-wrap gap-1">
                            <button
                                type="button"
                                aria-label="No icon"
                                class=move || {
                                    cn!(
                                        "flex size-7 items-center justify-center rounded-md border border-input text-muted-foreground",
                                        if current_icon.get().is_none() {
                                            "border-ring bg-accent"
                                        } else {
                                            ""
                                        },
                                    )
                                }
                                on:click=move |_| {
                                    apply(library, &entry.get_value(), |o| o.icon = None)
                                }
                            >
                                <Icon icon=X size="14px" />
                            </button>

                            {CATEGORY_ICONS
                                .iter()
                                .map(|(key, icon)| {
                                    let key = *key;
                                    let icon = *icon;
                                    view! {
                                        <button
                                            type="button"
                                            aria-label=key
                                            class=move || {
                                                cn!(
                                                    "flex size-7 items-center justify-center rounded-md border border-transparent hover:bg-accent",
                                                    if current_icon.get().as_deref() == Some(key) {
                                                        "border-ring bg-accent"
                                                    } else {
                                                        ""
                                                    },
                                                )
                                            }
                                            on:click=move |_| {
                                                apply(
                                                    library,
                                                    &entry.get_value(),
                                                    |o| o.icon = Some(key.to_owned()),
                                                )
                                            }
                                        >
                                            <Icon icon=icon size="16px" />
                                        </button>
                                    }
                                })
                                .collect_view()}
                        </div>
                    </div>
                </PopoverContent>
            </PopoverPortal>
        </Popover>
    }
}

#[component]
fn OptionRow(
    #[prop(into)] title: String,
    #[prop(into)] hint: String,
    checked: RwSignal<bool>,
) -> impl IntoView {
    view! {
        <div class="flex items-center justify-between gap-4">
            <Label class="flex flex-col gap-0.5">
                <span>{title}</span>
                <span class="font-normal text-muted-foreground text-xs">{hint}</span>
            </Label>
            <Switch checked=checked />
        </div>
    }
}

#[component]
fn CreateRow() -> impl IntoView {
    let library = Library::expect();
    let name = RwSignal::new(String::new());

    let submit = move || {
        let trimmed = name.get_untracked().trim().to_owned();
        if trimmed.is_empty() {
            return;
        }

        library.create_category(trimmed);
        name.set(String::new());
    };

    view! {
        <div class="flex items-center gap-1.5 border-border border-t pt-3">
            <Input
                class="h-8"
                model=name
                attr:placeholder="New category…"
                attr:aria-label="New category name"
                on:keydown=move |ev: leptos::ev::KeyboardEvent| {
                    if ev.key() == "Enter" {
                        submit();
                    }
                }
            />
            <Button
                size=ButtonSize::Sm
                disabled=Signal::derive(move || name.with(|n| n.trim().is_empty()))
                on_click=Callback::new(move |_| submit())
            >
                <Icon icon=PLUS />
                "Add"
            </Button>
        </div>
    }
}
