use leptos::prelude::*;
use leptos::task::spawn_local;
use nocomponents::primitives::tabs::{TabsListVariants, use_tabs};
use nocomponents::utils::types::Align;
use nomanga_dto::library::{
    CategoryFilter, CategorySort, EntryRef, LibraryItem, LibrarySearch, LibrarySearchField,
    RefreshScope,
};
use nomanga_dto::settings::appearance::LibraryLayout;
use phosphor_leptos::{
    ARROW_CLOCKWISE, ARROWS_DOWN_UP, BOOKS, CHECK_CIRCLE, FOLDER_SIMPLE, Icon, IconWeight,
    LOCK_KEY, MAGNIFYING_GLASS, ROWS, SLIDERS_HORIZONTAL, SQUARES_FOUR, TRASH, X,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::time::Duration;

use crate::components::brand::SketchRule;
use crate::components::library::bulk_categories_dialog::BulkCategoriesDialog;
use crate::components::library::category_lock_gate::CategoryLockGate;
use crate::components::library::edit_categories_dialog::EditCategoriesDialog;
use crate::components::library::library_card::LibraryCard;
use crate::components::library::library_list::LibraryList;
use crate::components::library::manage_categories_dialog::ManageCategoriesDialog;
use crate::components::library::visuals::category_icon;
use crate::components::manga::{MangaGrid, MangaGridSkeleton};
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::input::Input;
use crate::components::nc::popover::*;
use crate::components::nc::progress::Progress;
use crate::components::nc::select::*;
use crate::components::nc::switch::Switch;
use crate::components::nc::tabs::{Tabs, TabsList, TabsTrigger};
use crate::components::nc::toggle::{ToggleSize, ToggleVariant};
use crate::components::nc::toggle_group::{ToggleGroup, ToggleGroupItem, ToggleGroupType};
use crate::services::category_lock::CategoryLock;
use crate::services::debug::LibraryLock;
use crate::services::library::{Library, list_library};
use crate::services::persist::persistent;
use crate::services::settings::SettingsStore;

const ALL: &str = "all";
const UNCATEGORIZED: &str = "none";

const LAST_TAB_KEY: &str = "library.last-tab";
const SORT_KEY: &str = "library.sort";
const QUICK_FILTER_KEY: &str = "library.quick-filter";
const SEARCH_FIELD_KEY: &str = "library.search-field";

const SEARCH_DEBOUNCE: Duration = Duration::from_millis(250);

const SEARCH_FIELDS: [(LibrarySearchField, &str, &str); 5] = [
    (LibrarySearchField::Title, "title", "Title"),
    (LibrarySearchField::Author, "author", "Author"),
    (LibrarySearchField::Artist, "artist", "Artist"),
    (LibrarySearchField::Tag, "tag", "Tag"),
    (
        LibrarySearchField::Description,
        "description",
        "Description",
    ),
];

const SORT_MODES: [(CategorySort, &str, &str); 3] = [
    (CategorySort::Added, "added", "Recently added"),
    (CategorySort::Title, "title", "Title (A\u{2013}Z)"),
    (CategorySort::Unread, "unread", "Most unread"),
];

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum QuickFilter {
    All,
    Unread,
    Started,
    Completed,
}

const QUICK_FILTERS: [(QuickFilter, &str, &str); 4] = [
    (QuickFilter::All, "all", "All"),
    (QuickFilter::Unread, "unread", "Unread"),
    (QuickFilter::Started, "started", "Started"),
    (QuickFilter::Completed, "completed", "Completed"),
];

fn layout_key(layout: LibraryLayout) -> &'static str {
    if layout == LibraryLayout::List {
        "list"
    } else {
        "grid"
    }
}

fn layout_from_key(key: &str) -> LibraryLayout {
    if key == "list" {
        LibraryLayout::List
    } else {
        LibraryLayout::Grid
    }
}

fn quick_key(filter: QuickFilter) -> &'static str {
    QUICK_FILTERS
        .iter()
        .find(|(candidate, _, _)| *candidate == filter)
        .map_or("all", |(_, key, _)| *key)
}

fn quick_from_key(key: &str) -> QuickFilter {
    QUICK_FILTERS
        .iter()
        .find(|(_, candidate, _)| *candidate == key)
        .map_or(QuickFilter::All, |(filter, _, _)| *filter)
}

fn single_group_binding<T: Clone + PartialEq + Send + Sync + 'static>(
    current: Signal<T>,
    key_of: fn(T) -> &'static str,
    from_key: fn(&str) -> T,
    apply: impl Fn(T) + Send + Sync + 'static,
) -> (RwSignal<Vec<String>>, Callback<Vec<String>>) {
    let selected = RwSignal::new(vec![key_of(current.get_untracked()).to_owned()]);

    Effect::new(move |_| {
        let want = vec![key_of(current.get()).to_owned()];
        if selected.get_untracked() != want {
            selected.set(want);
        }
    });

    let on_change = Callback::new(move |next: Vec<String>| match next.first() {
        Some(key) => {
            let parsed = from_key(key);
            if parsed != current.get_untracked() {
                apply(parsed);
            }
        }
        None => {
            let keep = vec![key_of(current.get_untracked()).to_owned()];
            if selected.get_untracked() != keep {
                selected.set(keep);
            }
        }
    });

    (selected, on_change)
}

fn key_of(item: &LibraryItem) -> String {
    format!("{}/{}", item.source_id, item.manga_id)
}

fn entry_of(item: &LibraryItem) -> EntryRef {
    EntryRef {
        source_id: item.source_id.clone(),
        manga_id: item.manga_id.clone(),
    }
}

fn search_field_label(field: LibrarySearchField) -> &'static str {
    SEARCH_FIELDS
        .iter()
        .find(|(candidate, _, _)| *candidate == field)
        .map_or("Title", |(_, _, label)| *label)
}

fn search_field_value(field: LibrarySearchField) -> &'static str {
    SEARCH_FIELDS
        .iter()
        .find(|(candidate, _, _)| *candidate == field)
        .map_or("title", |(_, value, _)| *value)
}

fn search_field_from(value: &str) -> LibrarySearchField {
    SEARCH_FIELDS
        .iter()
        .find(|(_, candidate, _)| *candidate == value)
        .map_or(LibrarySearchField::Title, |(field, _, _)| *field)
}

fn sort_label(mode: CategorySort) -> &'static str {
    SORT_MODES
        .iter()
        .find(|(candidate, _, _)| *candidate == mode)
        .map_or("Recently added", |(_, _, label)| *label)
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

fn matches_quick(item: &LibraryItem, quick: QuickFilter) -> bool {
    let total = item.cached_total_chapters;
    let read = item.read_chapters;

    match quick {
        QuickFilter::All => true,
        QuickFilter::Unread => total - read > 0,
        QuickFilter::Started => read > 0,
        QuickFilter::Completed => total > 0 && read >= total,
    }
}

fn sort_items(mut items: Vec<LibraryItem>, sort: CategorySort) -> Vec<LibraryItem> {
    match sort {
        CategorySort::Title => items.sort_by(|a, b| a.title.cmp(&b.title)),
        CategorySort::Unread => items
            .sort_by_key(|item| std::cmp::Reverse(item.cached_total_chapters - item.read_chapters)),
        CategorySort::Added => {}
    }

    items
}

fn to_filter(tab: &str) -> CategoryFilter {
    match tab {
        ALL => CategoryFilter::All,
        UNCATEGORIZED => CategoryFilter::Uncategorized,
        id => CategoryFilter::Category { id: id.to_owned() },
    }
}

#[component]
pub fn LibraryPage() -> impl IntoView {
    let library = Library::expect();
    let settings = SettingsStore::expect();
    let lock = LibraryLock::expect();
    let category_lock = CategoryLock::expect();

    library.ensure_loaded();
    lock.ensure_loaded();

    let tab = persistent(LAST_TAB_KEY, ALL.to_owned());
    let sort = persistent(SORT_KEY, CategorySort::Added);
    let quick = persistent(QUICK_FILTER_KEY, QuickFilter::All);
    let search_field = persistent(SEARCH_FIELD_KEY, LibrarySearchField::Title);

    let editing = RwSignal::new(None::<LibraryItem>);
    let selection_mode = RwSignal::new(false);
    let selected = RwSignal::new(HashSet::<String>::new());
    let bulk_open = RwSignal::new(false);

    let filter = Signal::derive(move || to_filter(&tab.get()));

    // --- search ------------------------------------------------------------

    let draft = RwSignal::new(String::new());
    let query = RwSignal::new(String::new());
    let pending = StoredValue::new(None::<TimeoutHandle>);

    Effect::new(move |_| {
        let value = draft.get();

        pending.update_value(|handle| {
            if let Some(handle) = handle.take() {
                handle.clear();
            }
        });

        if value == query.get_untracked() {
            return;
        }

        if let Ok(handle) = set_timeout_with_handle(move || query.set(value), SEARCH_DEBOUNCE) {
            pending.set_value(Some(handle));
        }
    });

    // --- lock gating -------------------------------------------------------

    let active_category = Signal::derive(move || {
        let CategoryFilter::Category { id } = filter.get() else {
            return None;
        };

        library
            .categories
            .get()
            .unwrap_or_default()
            .into_iter()
            .find(|category| category.id == id)
    });

    let active_id = Signal::derive(move || active_category.get().map(|c| c.id));

    // A locked flag only gates while a password exists to open it with; a
    // backup restored without one would otherwise strand the category.
    let gated = Signal::derive(move || {
        active_category.get().is_some_and(|c| c.locked) && lock.is_set.get() == Some(true)
    });
    let unlocked = category_lock.is_unlocked(active_id);

    // Until both the categories and the password status are in, a category tab
    // could turn out to be a locked one, so it is held shut rather than fetched.
    let undecided = Signal::derive(move || {
        matches!(filter.get(), CategoryFilter::Category { .. })
            && (library.categories.with(Option::is_none) || lock.is_set.with(Option::is_none))
    });
    let locked = Memo::new(move |_| undecided.get() || gated.get() && !unlocked.get());

    category_lock.start_session(settings.system(), active_id);

    // --- store bindings ----------------------------------------------------

    // Every write is guarded on the current value. `set` notifies even when
    // nothing changed, and each of these feeds `track_query` — unguarded they
    // turn one navigation into a burst of identical `list_library` calls. The
    // filter and its lock go in together, or `track_query` could run between
    // them and fetch a locked category under the last tab's answer.
    Effect::new(move |_| {
        let next_locked = locked.get();
        let next_filter = filter.get();

        if library.locked.get_untracked() != next_locked {
            library.locked.set(next_locked);
        }
        if library.filter.get_untracked() != next_filter {
            library.filter.set(next_filter);
        }
    });
    Effect::new(move |_| {
        let text = query.get().trim().to_owned();
        let next = (!text.is_empty()).then(|| LibrarySearch {
            field: search_field.get(),
            query: text,
        });

        if library.search.get_untracked() != next {
            library.search.set(next);
        }
    });

    library.track_query();

    // A category can be deleted from the dialog while its own tab is open.
    Effect::new(move |_| {
        let CategoryFilter::Category { id } = filter.get() else {
            return;
        };
        let Some(categories) = library.categories.get() else {
            return;
        };

        if !categories.iter().any(|category| category.id == id) {
            tab.set(ALL.to_owned());
        }
    });

    let show_uncategorized = RwSignal::new(false);
    Effect::new(move |_| {
        // Re-probed whenever the list changes, since a move out of every
        // category is what makes the tab appear.
        library.items.track();

        spawn_local(async move {
            if let Ok(rows) = list_library(CategoryFilter::Uncategorized, None).await {
                let next = !rows.is_empty();
                if show_uncategorized
                    .try_get_untracked()
                    .is_some_and(|shown| shown != next)
                {
                    show_uncategorized.try_set(next);
                }
            }
        });
    });

    // --- derived list ------------------------------------------------------

    let items = Signal::derive(move || {
        if locked.get() {
            return Vec::new();
        }

        let base = library.items.get().unwrap_or_default();
        let sorted = match filter.get() {
            CategoryFilter::Category { .. } => base,
            _ => sort_items(base, sort.get()),
        };

        match quick.get() {
            QuickFilter::All => sorted,
            quick => sorted
                .into_iter()
                .filter(|item| matches_quick(item, quick))
                .collect(),
        }
    });

    let selected_items = Signal::derive(move || {
        items
            .get()
            .into_iter()
            .filter(|item| selected.with(|set| set.contains(&key_of(item))))
            .collect::<Vec<_>>()
    });

    let exit_selection = move || {
        selection_mode.set(false);
        selected.set(HashSet::new());
    };

    // Switching tabs drops a selection that was made against the old list.
    Effect::new(move |previous: Option<String>| {
        let current = tab.get();
        if previous.is_some_and(|previous| previous != current) {
            exit_selection();
        }
        current
    });

    let toggle_select = Callback::new(move |item: LibraryItem| {
        selected.update(|set| {
            let key = key_of(&item);
            if !set.remove(&key) {
                set.insert(key);
            }
        });
    });

    let start_select = Callback::new(move |item: LibraryItem| {
        selection_mode.set(true);
        selected.set(HashSet::from([key_of(&item)]));
    });

    let edit_categories = Callback::new(move |item: LibraryItem| editing.set(Some(item)));
    let remove_one = Callback::new(move |item: LibraryItem| {
        library.remove(item.source_id, item.manga_id);
    });

    let all_selected = Signal::derive(move || {
        !items.with(Vec::is_empty) && selected.with(HashSet::len) == items.with(Vec::len)
    });

    let toggle_all = move || {
        if all_selected.get_untracked() {
            selected.set(HashSet::new());
        } else {
            selected.set(items.get_untracked().iter().map(key_of).collect());
        }
    };

    let remove_selected = move || {
        let entries = selected_items
            .get_untracked()
            .iter()
            .map(entry_of)
            .collect::<Vec<_>>();

        library
            .notice
            .set(Some(format!("Removed {} series", entries.len())));
        library.bulk_remove(entries);
        exit_selection();
    };

    let tab_scope = move || match filter.get_untracked() {
        CategoryFilter::Category { id } => RefreshScope::Category { id },
        _ => RefreshScope::All,
    };

    // --- appearance --------------------------------------------------------

    let appearance = settings.appearance();
    let card_size = Signal::derive(move || appearance.get().card_size);
    let layout = settings.bind(
        |s| s.appearance.library_layout,
        |s, value| s.appearance.library_layout = value,
    );
    let show_unread_badge = settings.bind(
        |s| s.appearance.show_unread_badge,
        |s, value| s.appearance.show_unread_badge = value,
    );

    let manage_open = RwSignal::new(false);
    let refreshing = library.refreshing;
    let percent = library.percent();

    let (layout_group, on_layout_group) = single_group_binding(
        Signal::derive(move || layout.get()),
        layout_key,
        layout_from_key,
        move |next| layout.set(next),
    );
    let (quick_group, on_quick_group) = single_group_binding(
        Signal::derive(move || quick.get()),
        quick_key,
        quick_from_key,
        move |next| quick.set(next),
    );

    view! {
        <div class="relative isolate flex h-full flex-col overflow-hidden">
            <div
                aria-hidden="true"
                class="bg-manga-tone pointer-events-none absolute inset-x-0 top-0 -z-10 h-44"
            />
            <div class="flex items-center justify-between gap-4 px-6 pt-6">
                <div>
                    <h1 class="font-heading font-semibold text-2xl">"Library"</h1>
                    <SketchRule />
                </div>

                <div class="flex items-center gap-1">
                    <Button
                        variant=ButtonVariant::Ghost
                        disabled=refreshing
                        on_click=Callback::new(move |_| library.refresh(tab_scope(), true, false))
                    >
                        <span class=move || if refreshing.get() { "animate-spin" } else { "" }>
                            <Icon icon=ARROW_CLOCKWISE />
                        </span>
                        {move || match filter.get() {
                            CategoryFilter::Category { .. } => "Update category",
                            _ => "Check updates",
                        }}
                    </Button>

                    <Button
                        variant=ButtonVariant::Ghost
                        on_click=Callback::new(move |_| {
                            if selection_mode.get_untracked() {
                                exit_selection();
                            } else {
                                selection_mode.set(true);
                            }
                        })
                    >
                        <Icon icon=CHECK_CIRCLE />
                        {move || if selection_mode.get() { "Done" } else { "Select" }}
                    </Button>

                    <Button
                        size=ButtonSize::Lg
                        variant=ButtonVariant::Ghost
                        on_click=Callback::new(move |_| manage_open.set(true))
                    >
                        <Icon icon=SLIDERS_HORIZONTAL />
                        "Manage categories"
                    </Button>
                </div>
            </div>

            <div class="px-6 pt-4">
                <Tabs default_value=tab.get_untracked()>
                    <TabSync tab=tab />
                    <TabsList
                        variant=TabsListVariants::Line
                        class="no-scrollbar h-auto max-w-full items-center overflow-x-auto pb-2"
                    >
                        <TabsTrigger value=ALL>"All"</TabsTrigger>

                        <For
                            each=move || library.categories.get().unwrap_or_default()
                            key=|category| category.id.clone()
                            children=move |category| {
                                view! { <CategoryTab id=category.id /> }
                            }
                        />

                        <Show when=move || {
                            show_uncategorized.get()
                                || matches!(filter.get(), CategoryFilter::Uncategorized)
                        }>
                            <TabsTrigger value=UNCATEGORIZED>"Uncategorized"</TabsTrigger>
                        </Show>
                    </TabsList>
                </Tabs>
            </div>

            <div class="flex items-center gap-2 px-6 pt-3">
                <div class="relative min-w-0 max-w-sm flex-1">
                    <span class="absolute top-1/2 left-3 -translate-y-1/2 text-muted-foreground">
                        <Icon icon=MAGNIFYING_GLASS size="16px" />
                    </span>
                    <Input
                        class="pl-9"
                        model=draft
                        attr:aria-label=move || {
                            format!(
                                "Search library by {}",
                                search_field_label(search_field.get()).to_lowercase(),
                            )
                        }
                        attr:placeholder=move || {
                            format!(
                                "Search {}…",
                                search_field_label(search_field.get()).to_lowercase(),
                            )
                        }
                    />
                    <Show when=move || !draft.with(String::is_empty)>
                        <button
                            type="button"
                            aria-label="Clear search"
                            class="absolute top-1/2 right-3 -translate-y-1/2 text-muted-foreground hover:text-foreground"
                            on:click=move |_| {
                                draft.set(String::new());
                                query.set(String::new());
                            }
                        >
                            <Icon icon=X size="14px" />
                        </button>
                    </Show>
                </div>

                <FieldSelect field=search_field />

                <div class="ml-auto flex items-center gap-1">
                    <Show when=move || !matches!(filter.get(), CategoryFilter::Category { .. })>
                        <SortSelect sort=sort />
                    </Show>

                    <Popover>
                        <PopoverTrigger variant=ButtonVariant::Ghost attr:aria-label="View options">
                            {move || {
                                let icon = if layout.get() == LibraryLayout::List {
                                    ROWS
                                } else {
                                    SQUARES_FOUR
                                };
                                view! { <Icon icon=icon /> }
                            }}
                            "View"
                        </PopoverTrigger>
                        <PopoverPortal>
                            <PopoverContent align=Align::End class="p-2 w-56 gap-3" padded=false>
                                <div class="flex flex-col gap-1.5">
                                    <span class="font-medium text-muted-foreground text-xs">
                                        "Layout"
                                    </span>
                                    <ToggleGroup
                                        kind=ToggleGroupType::Single
                                        variant=ToggleVariant::Outline
                                        size=ToggleSize::Sm
                                        class="w-full"
                                        value=layout_group
                                        on_value_change=on_layout_group
                                    >
                                        <ToggleGroupItem
                                            value="grid"
                                            class="flex-1 text-muted-foreground data-[state=on]:border-primary data-[state=on]:bg-primary/10 data-[state=on]:text-foreground"
                                        >
                                            <Icon icon=SQUARES_FOUR />
                                            "Grid"
                                        </ToggleGroupItem>
                                        <ToggleGroupItem
                                            value="list"
                                            class="flex-1 text-muted-foreground data-[state=on]:border-primary data-[state=on]:bg-primary/10 data-[state=on]:text-foreground"
                                        >
                                            <Icon icon=ROWS />
                                            "List"
                                        </ToggleGroupItem>
                                    </ToggleGroup>
                                </div>

                                <div class="flex items-center justify-between gap-2">
                                    <span class="text-sm">"Unread badges"</span>
                                    <Switch checked=show_unread_badge />
                                </div>
                            </PopoverContent>
                        </PopoverPortal>
                    </Popover>
                </div>
            </div>

            <div class="no-scrollbar flex overflow-x-auto px-6 pt-2.5 pb-1">
                <ToggleGroup
                    kind=ToggleGroupType::Single
                    class="gap-1.5"
                    value=quick_group
                    on_value_change=on_quick_group
                >
                    {QUICK_FILTERS
                        .iter()
                        .map(|(_, value, label)| {
                            view! {
                                <ToggleGroupItem
                                    value=*value
                                    class="h-auto shrink-0 rounded-full! border border-border px-3 py-1 font-medium text-xs text-muted-foreground data-[state=off]:hover:bg-muted data-[state=on]:border-primary data-[state=on]:bg-primary data-[state=on]:text-primary-foreground"
                                >
                                    {*label}
                                </ToggleGroupItem>
                            }
                        })
                        .collect_view()}
                </ToggleGroup>
            </div>

            <Show when=move || library.progress.with(Option::is_some)>
                <div class="space-y-1 px-6 pt-3">
                    <Progress value=Signal::derive(move || Some(f64::from(percent.get()))) />
                    <p class="text-muted-foreground text-xs">
                        {move || {
                            library
                                .progress
                                .with(|progress| {
                                    progress
                                        .as_ref()
                                        .map(|p| {
                                            let title = if p.current_title.is_empty() {
                                                "Finishing…"
                                            } else {
                                                &p.current_title
                                            };
                                            format!(
                                                "{}% · {title} ({}/{})",
                                                percent.get_untracked(),
                                                p.done,
                                                p.total,
                                            )
                                        })
                                        .unwrap_or_default()
                                })
                        }}
                    </p>
                </div>
            </Show>

            <Show when=move || selection_mode.get()>
                <div class="flex items-center gap-2 border-border border-b px-6 py-2">
                    <span class="font-mono text-xs tabular-nums">
                        {move || format!("{} selected", selected.with(HashSet::len))}
                    </span>
                    <Button
                        class="ml-2"
                        size=ButtonSize::Sm
                        variant=ButtonVariant::Ghost
                        disabled=Signal::derive(move || items.with(Vec::is_empty))
                        on_click=Callback::new(move |_| toggle_all())
                    >
                        {move || if all_selected.get() { "Clear all" } else { "Select all" }}
                    </Button>

                    <div class="ml-auto flex items-center gap-1">
                        <Button
                            size=ButtonSize::Sm
                            variant=ButtonVariant::Outline
                            disabled=Signal::derive(move || {
                                selected.with(HashSet::is_empty) || refreshing.get()
                            })
                            on_click=Callback::new(move |_| {
                                let entries = selected_items
                                    .get_untracked()
                                    .iter()
                                    .map(entry_of)
                                    .collect::<Vec<_>>();
                                library.refresh(RefreshScope::Entries { entries }, true, false);
                            })
                        >
                            <span class=move || if refreshing.get() { "animate-spin" } else { "" }>
                                <Icon icon=ARROW_CLOCKWISE />
                            </span>
                            "Update"
                        </Button>

                        <Button
                            size=ButtonSize::Sm
                            variant=ButtonVariant::Outline
                            disabled=Signal::derive(move || selected.with(HashSet::is_empty))
                            on_click=Callback::new(move |_| bulk_open.set(true))
                        >
                            <Icon icon=FOLDER_SIMPLE />
                            "Manage categories"
                        </Button>

                        <Button
                            class="text-destructive"
                            size=ButtonSize::Sm
                            variant=ButtonVariant::Ghost
                            disabled=Signal::derive(move || selected.with(HashSet::is_empty))
                            on_click=Callback::new(move |_| remove_selected())
                        >
                            <Icon icon=TRASH />
                            "Remove"
                        </Button>

                        <Button
                            size=ButtonSize::IconSm
                            variant=ButtonVariant::Ghost
                            on_click=Callback::new(move |_| exit_selection())
                        >
                            <Icon icon=X />
                        </Button>
                    </div>
                </div>
            </Show>

            <div class="min-h-0 flex-1 overflow-y-auto px-6 pt-4 pb-6">
                {move || {
                    if undecided.get() {
                        return view! { <MangaGridSkeleton size=Some(card_size.get()) /> }
                            .into_any();
                    }
                    if locked.get() {
                        return active_category
                            .get()
                            .map(|category| view! { <CategoryLockGate category=category /> })
                            .into_any();
                    }
                    if library.items.with(Option::is_none) {
                        return view! { <MangaGridSkeleton size=Some(card_size.get()) /> }
                            .into_any();
                    }
                    if let Some(error) = library.error.get() {
                        return view! { <p class="text-destructive text-sm">{error}</p> }.into_any();
                    }
                    if items.with(Vec::is_empty) {
                        let has_filter = !matches!(filter.get(), CategoryFilter::All)
                            || quick.get() != QuickFilter::All || !query.with(String::is_empty);
                        return view! { <EmptyState has_filter=has_filter /> }.into_any();
                    }
                    if layout.get() == LibraryLayout::List {
                        return view! {
                            <LibraryList
                                items=items
                                selection_mode=selection_mode
                                selected=selected
                                on_toggle_select=toggle_select
                                on_start_select=start_select
                                on_edit_categories=edit_categories
                                on_remove=remove_one
                            />
                        }
                            .into_any();
                    }

                    view! {
                        <MangaGrid size=Some(
                            card_size.get(),
                        )>
                            {items
                                .get()
                                .into_iter()
                                .map(|item| {
                                    let key = key_of(&item);
                                    let is_selected = Memo::new(move |_| {
                                        selected.with(|set| set.contains(&key))
                                    });

                                    view! {
                                        <LibraryCard
                                            item=item
                                            selection_mode=selection_mode
                                            selected=is_selected
                                            on_toggle_select=toggle_select
                                            on_start_select=start_select
                                            on_edit_categories=edit_categories
                                            on_remove=remove_one
                                        />
                                    }
                                })
                                .collect_view()}
                        </MangaGrid>
                    }
                        .into_any()
                }}
            </div>

            <ManageCategoriesDialog open=manage_open />

            <BulkCategoriesDialog
                items=selected_items
                open=bulk_open
                on_applied=Callback::new(move |()| exit_selection())
            />

            <EditCategoriesDialog item=editing />
        </div>
    }
}

/// `TabsRoot` owns the active tab, so the route's persisted value is mirrored
/// in from inside the provider rather than passed down as a controlled prop.
#[component]
fn TabSync(tab: RwSignal<String>) -> impl IntoView {
    let ctx = use_tabs();

    Effect::new(move |_| {
        let next = ctx.current_tab.get();
        if tab.get_untracked() != next {
            tab.set(next);
        }
    });
    Effect::new(move |_| {
        let want = tab.get();
        if ctx.current_tab.get_untracked() != want {
            ctx.set_tab(want);
        }
    });
}

/// Looked up by id rather than handed the category itself: the `For` above keys
/// on the id, so a category that is recoloured, locked or renamed keeps its key
/// and never re-runs this. A snapshot taken here would go on showing the state
/// the category had the first time its tab appeared.
#[component]
fn CategoryTab(id: String) -> impl IntoView {
    let library = Library::expect();
    let lock = LibraryLock::expect();
    let id = StoredValue::new(id);

    let category = Signal::derive(move || {
        library
            .categories
            .get()
            .unwrap_or_default()
            .into_iter()
            .find(|category| category.id == id.get_value())
    });

    let show_lock = Signal::derive(move || {
        category.get().is_some_and(|c| c.locked) && lock.is_set.get() == Some(true)
    });

    view! {
        <TabsTrigger value=id.get_value()>
            <Show
                when=move || show_lock.get()
                fallback=move || {
                    let category = category.get();
                    let color = category
                        .as_ref()
                        .and_then(|c| c.color.clone())
                        .map(|color| format!("color:{color}"))
                        .unwrap_or_default();

                    category
                        .and_then(|c| category_icon(c.icon.as_deref()))
                        .map(|icon| {
                            view! {
                                <span style=color>
                                    <Icon icon=icon size="15px" weight=IconWeight::Fill />
                                </span>
                            }
                        })
                }
            >
                <Icon icon=LOCK_KEY size="15px" weight=IconWeight::Fill />
            </Show>
            {move || category.get().map(|c| c.name).unwrap_or_default()}
        </TabsTrigger>
    }
}

fn field_items() -> Vec<(String, String)> {
    SEARCH_FIELDS
        .iter()
        .map(|(_, value, label)| ((*value).to_owned(), (*label).to_owned()))
        .collect()
}

fn sort_mode_items() -> Vec<(String, String)> {
    SORT_MODES
        .iter()
        .map(|(_, value, label)| ((*value).to_owned(), (*label).to_owned()))
        .collect()
}

#[component]
fn FieldSelect(field: RwSignal<LibrarySearchField>) -> impl IntoView {
    let value = RwSignal::new(Some(search_field_value(field.get_untracked()).to_owned()));

    Effect::new(move |_| {
        if let Some(next) = value.get() {
            let next = search_field_from(&next);
            if field.get_untracked() != next {
                field.set(next);
            }
        }
    });

    view! {
        <Select value=value class="w-36 shrink-0" items=field_items()>
            <SelectTrigger class="h-8 w-full">
                <SelectValue placeholder="Search field" />
            </SelectTrigger>
            <SelectPortal>
                <SelectContent>
                    {SEARCH_FIELDS
                        .iter()
                        .map(|(_, value, label)| {
                            view! { <SelectItem value=*value>{*label}</SelectItem> }
                        })
                        .collect_view()}
                </SelectContent>
            </SelectPortal>
        </Select>
    }
}

#[component]
fn SortSelect(sort: RwSignal<CategorySort>) -> impl IntoView {
    let value = RwSignal::new(Some(sort_value(sort.get_untracked()).to_owned()));

    Effect::new(move |_| {
        if let Some(next) = value.get() {
            let next = sort_from(&next);
            if sort.get_untracked() != next {
                sort.set(next);
            }
        }
    });

    view! {
        <Select value=value class="w-auto shrink-0" items=sort_mode_items()>
            <SelectTrigger class="h-8 w-auto gap-1.5 border-0 bg-transparent px-2 shadow-none hover:bg-muted">
                <Icon icon=ARROWS_DOWN_UP />
                <SelectValue placeholder=sort_label(sort.get_untracked()) />
            </SelectTrigger>
            <SelectPortal>
                <SelectContent class="w-40">
                    {SORT_MODES
                        .iter()
                        .map(|(_, value, label)| {
                            view! { <SelectItem value=*value>{*label}</SelectItem> }
                        })
                        .collect_view()}
                </SelectContent>
            </SelectPortal>
        </Select>
    }
}

#[component]
fn EmptyState(#[prop(into)] has_filter: Signal<bool>) -> impl IntoView {
    view! {
        <div class="flex flex-col items-center justify-center gap-3 py-24 text-center">
            <span class="text-muted-foreground">
                <Icon icon=BOOKS size="40px" />
            </span>
            <div>
                <p class="font-medium">
                    {move || {
                        if has_filter.get() { "Nothing here" } else { "Your library is empty" }
                    }}
                </p>
                <p class="mt-1 text-muted-foreground text-sm">
                    {move || {
                        if has_filter.get() {
                            "No series in this category yet."
                        } else {
                            "Add series from Browse to see them here."
                        }
                    }}
                </p>
            </div>
        </div>
    }
}
