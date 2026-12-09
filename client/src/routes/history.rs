use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use nocomponents::utils::types::Align;
use nomanga_dto::history::{ContinueReadingItem, HistoryEntryRef};
use phosphor_leptos::{BOOK, BOOK_OPEN, CLOCK_COUNTER_CLOCKWISE, DOTS_THREE_VERTICAL, Icon, TRASH};
use std::collections::HashSet;
use std::hash::Hash;

use crate::components::brand::SketchRule;
use crate::components::manga::cover_image::CoverImage;
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::checkbox::Checkbox;
use crate::components::nc::dropdown_menu::*;
use crate::components::nc::skeleton::Skeleton;
use crate::components::nc::table::*;
use crate::routes::paths::{manga_path, read_path};
use crate::services::dates;
use crate::services::history::History;

/// Enough to reach back a few months for most readers; the home screen's
/// shorter list is a prefix of this one.
const HISTORY_LIMIT: i32 = 100;

/// One series' place in the history, which is what a row stands for and what
/// a removal takes out.
type EntryKey = (String, String);

fn key_of(item: &ContinueReadingItem) -> EntryKey {
    (item.source_id.clone(), item.manga_id.clone())
}

/// The selection as it applies to what is on screen. Rows can leave under a
/// selection -- removed here, or dropped by a refetch -- and a count that
/// still included them would offer to remove things that are already gone.
fn prune_selection<K: Eq + Hash + Clone>(
    selected: &HashSet<K>,
    present: impl IntoIterator<Item = K>,
) -> HashSet<K> {
    present
        .into_iter()
        .filter(|key| selected.contains(key))
        .collect()
}

fn toggle_keys<K: Eq + Hash>(
    selected: &mut HashSet<K>,
    keys: impl IntoIterator<Item = K>,
    on: bool,
) {
    for key in keys {
        if on {
            selected.insert(key);
        } else {
            selected.remove(&key);
        }
    }
}

#[derive(Clone)]
struct Group<T> {
    key: String,
    heading: String,
    entries: Vec<T>,
}

/// Runs of the same bucket, in the order the list arrives in. The list comes
/// newest first, so this is also newest bucket first.
fn group_entries_by<T>(
    items: impl IntoIterator<Item = T>,
    mut bucket: impl FnMut(&T) -> (String, String),
) -> Vec<Group<T>> {
    let mut groups: Vec<Group<T>> = Vec::new();

    for item in items {
        let (key, heading) = bucket(&item);

        match groups.iter_mut().find(|group| group.key == key) {
            Some(group) => group.entries.push(item),
            None => groups.push(Group {
                key,
                heading,
                entries: vec![item],
            }),
        }
    }

    groups
}

fn updated_millis(item: &ContinueReadingItem) -> f64 {
    item.updated_at.timestamp_millis() as f64
}

fn resume_label(item: &ContinueReadingItem) -> String {
    if item.last_chapter_done {
        "Finished".to_owned()
    } else {
        format!("Page {}", item.last_page + 1)
    }
}

#[component]
pub fn HistoryPage() -> impl IntoView {
    let history = History::expect();
    history.refresh(HISTORY_LIMIT);

    let selected = RwSignal::new(HashSet::<EntryKey>::new());

    let live_selected = Memo::new(move |_| {
        selected.with(|selected| {
            history
                .resuming
                .with(|items| prune_selection(selected, items.iter().flatten().map(key_of)))
        })
    });

    let groups = Signal::derive(move || {
        history.resuming.with(|items| {
            group_entries_by(items.iter().flatten().cloned(), |item| {
                let bucket = dates::bucket_at(updated_millis(item));
                (bucket.key, bucket.heading)
            })
        })
    });

    let remove_selected = move |_| {
        let chosen = live_selected.get_untracked();
        let entries = history.resuming.with_untracked(|items| {
            items
                .iter()
                .flatten()
                .filter(|item| chosen.contains(&key_of(item)))
                .map(|item| HistoryEntryRef {
                    source_id: item.source_id.clone(),
                    manga_id: item.manga_id.clone(),
                })
                .collect::<Vec<_>>()
        });

        history.remove_entries(
            entries,
            Some(Callback::new(move |_| {
                selected.try_set(HashSet::new());
            })),
        );
    };

    let body = move || {
        let loaded = history.resuming.with(Option::is_some);

        if !loaded {
            if let Some(err) = history.error.get() {
                return view! { <p class="text-destructive text-sm">{err}</p> }.into_any();
            }
            return view! { <HistorySkeleton /> }.into_any();
        }

        let groups = groups.get();

        if groups.is_empty() {
            return view! { <EmptyState /> }.into_any();
        }

        groups
            .into_iter()
            .map(|group| {
                view! {
                    <HistoryGroup
                        heading=group.heading
                        entries=group.entries
                        selected=selected
                        live_selected=live_selected
                    />
                }
            })
            .collect_view()
            .into_any()
    };

    view! {
        <div class="relative isolate flex h-full flex-col overflow-hidden">
            <div
                aria-hidden="true"
                class="bg-manga-tone pointer-events-none absolute inset-x-0 top-0 -z-10 h-44"
            />
            <div class="flex min-h-14 items-center justify-between gap-4 px-6 pt-6">
                <div>
                    <h1 class="font-heading font-semibold text-2xl">"History"</h1>
                    <SketchRule />
                </div>

                <Show when=move || live_selected.with(|selected| !selected.is_empty())>
                    <div class="flex items-center gap-3">
                        <span class="font-mono text-muted-foreground text-xs tabular-nums">
                            {move || format!("{} selected", live_selected.with(HashSet::len))}
                        </span>
                        <Button
                            size=ButtonSize::Sm
                            variant=ButtonVariant::Destructive
                            disabled=Signal::derive(move || history.removing.get())
                            on_click=Callback::new(remove_selected)
                        >
                            <Icon icon=TRASH />
                            "Remove"
                        </Button>
                    </div>
                </Show>
            </div>

            <div class="min-h-0 flex-1 space-y-8 overflow-y-auto px-6 pt-4 pb-6">{body}</div>
        </div>
    }
}

#[component]
fn HistoryGroup(
    heading: String,
    entries: Vec<ContinueReadingItem>,
    selected: RwSignal<HashSet<EntryKey>>,
    live_selected: Memo<HashSet<EntryKey>>,
) -> impl IntoView {
    let keys = StoredValue::new(entries.iter().map(key_of).collect::<Vec<_>>());
    let total = entries.len();

    let count = Memo::new(move |_| {
        live_selected.with(|selected| {
            keys.with_value(|keys| keys.iter().filter(|key| selected.contains(*key)).count())
        })
    });

    let all = RwSignal::new(false);
    Effect::new(move |_| {
        let on = total > 0 && count.get() == total;
        if all.get_untracked() != on {
            all.set(on);
        }
    });

    let label = format!("Select all in {heading}");

    view! {
        <section>
            <h2 class="mb-2 font-medium text-muted-foreground text-sm">{heading}</h2>
            <Table class="table-fixed">
                <TableHeader>
                    <TableRow>
                        <TableHead class="w-10">
                            <Checkbox
                                checked=all
                                indeterminate=Signal::derive(move || {
                                    let count = count.get();
                                    count > 0 && count < total
                                })
                                on_checked_change=Callback::new(move |on: bool| {
                                    selected
                                        .update(|selected| {
                                            toggle_keys(selected, keys.get_value(), on)
                                        })
                                })
                                attr:aria-label=label
                            />
                        </TableHead>
                        <TableHead>"Title"</TableHead>
                        <TableHead class="hidden w-44 md:table-cell">"Chapter"</TableHead>
                        <TableHead class="hidden w-40 sm:table-cell">"Progress"</TableHead>
                        <TableHead class="w-28 text-right">"Last read"</TableHead>
                        <TableHead class="w-14" />
                    </TableRow>
                </TableHeader>
                <TableBody>
                    {entries
                        .into_iter()
                        .map(|item| {
                            view! {
                                <HistoryRow item=item selected=selected live_selected=live_selected />
                            }
                        })
                        .collect_view()}
                </TableBody>
            </Table>
        </section>
    }
}

#[component]
fn HistoryRow(
    item: ContinueReadingItem,
    selected: RwSignal<HashSet<EntryKey>>,
    live_selected: Memo<HashSet<EntryKey>>,
) -> impl IntoView {
    let navigate = StoredValue::new(use_navigate());
    let key = StoredValue::new(key_of(&item));

    let is_selected = Memo::new(move |_| {
        live_selected.with(|selected| key.with_value(|key| selected.contains(key)))
    });

    let checked = RwSignal::new(false);
    Effect::new(move |_| {
        let on = is_selected.get();
        if checked.get_untracked() != on {
            checked.set(on);
        }
    });

    let read = StoredValue::new(read_path(
        &item.source_id,
        &item.manga_id,
        &item.last_chapter_id,
    ));
    let manga = StoredValue::new(manga_path(&item.source_id, &item.manga_id));

    let go = move |path: StoredValue<String>| {
        navigate.with_value(|navigate| navigate(&path.get_value(), Default::default()));
    };

    let chapter = item
        .last_chapter_title
        .clone()
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| item.last_chapter_id.clone());
    let resume = resume_label(&item);
    let last_read = dates::relative_at(updated_millis(&item));
    let select_label = format!("Select {}", item.title);

    view! {
        <TableRow class="group" selected=is_selected>
            <TableCell>
                <Checkbox
                    checked=checked
                    on_checked_change=Callback::new(move |on: bool| {
                        selected.update(|selected| toggle_keys(selected, [key.get_value()], on))
                    })
                    attr:aria-label=select_label
                />
            </TableCell>

            <TableCell class="max-w-0 overflow-hidden">
                <a
                    href=read.get_value()
                    class="flex w-full min-w-0 items-center gap-3"
                    on:click=move |ev: leptos::ev::MouseEvent| {
                        if ev.ctrl_key() || ev.meta_key() {
                            return;
                        }
                        ev.prevent_default();
                        go(read);
                    }
                >
                    <CoverImage
                        source_id=item.source_id.clone()
                        url=item.cover_url.clone()
                        alt=item.title.clone()
                        class="h-12 w-8 shrink-0 rounded-sm object-cover"
                        icon_size=12
                    />
                    <span class="min-w-0 flex-1 truncate font-medium">{item.title.clone()}</span>
                </a>
            </TableCell>

            <TableCell class="hidden max-w-0 truncate text-muted-foreground text-sm md:table-cell">
                {chapter}
            </TableCell>

            <TableCell class="hidden text-muted-foreground text-sm sm:table-cell">{resume}</TableCell>

            <TableCell class="text-right text-muted-foreground text-xs tabular-nums">
                {last_read}
            </TableCell>

            <TableCell>
                <DropdownMenu>
                    <DropdownMenuTrigger
                        size=ButtonSize::IconSm
                        variant=ButtonVariant::Ghost
                        class="opacity-0 transition-opacity focus-visible:opacity-100 group-hover:opacity-100 data-[state=open]:opacity-100 aria-expanded:opacity-100"
                        attr:aria-label="Open menu"
                    >
                        <Icon icon=DOTS_THREE_VERTICAL />
                    </DropdownMenuTrigger>
                    <DropdownMenuPortal>
                        <DropdownMenuContent align=Align::End>
                            <DropdownMenuItem on_click=Callback::new(move |_| go(read))>
                                <Icon icon=BOOK_OPEN />
                                "Read"
                            </DropdownMenuItem>
                            <DropdownMenuItem on_click=Callback::new(move |_| go(manga))>
                                <Icon icon=BOOK />
                                "Go to Manga"
                            </DropdownMenuItem>
                        </DropdownMenuContent>
                    </DropdownMenuPortal>
                </DropdownMenu>
            </TableCell>
        </TableRow>
    }
}

#[component]
fn HistorySkeleton() -> impl IntoView {
    view! {
        <div class="space-y-2">
            {(0..8)
                .map(|_| {
                    view! {
                        <div class="flex items-center gap-3 py-1.5">
                            <Skeleton class="size-4.5 shrink-0" />
                            <Skeleton class="aspect-2/3 w-8 shrink-0" />
                            <Skeleton class="h-4 w-1/3" />
                        </div>
                    }
                })
                .collect_view()}
        </div>
    }
}

#[component]
fn EmptyState() -> impl IntoView {
    view! {
        <div class="flex flex-col items-center justify-center gap-3 py-24 text-center">
            <span class="text-muted-foreground">
                <Icon icon=CLOCK_COUNTER_CLOCKWISE size="40px" />
            </span>
            <div>
                <p class="font-medium">"No reading history"</p>
                <p class="mt-1 text-muted-foreground text-sm">
                    "Chapters you read show up here so you can pick up where you left off."
                </p>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(pairs: &[(&str, &str)]) -> Vec<EntryKey> {
        pairs
            .iter()
            .map(|(source, manga)| (source.to_string(), manga.to_string()))
            .collect()
    }

    fn item(source_id: &str, manga_id: &str, done: bool, page: i32) -> ContinueReadingItem {
        serde_json::from_value(serde_json::json!({
            "source_id": source_id,
            "manga_id": manga_id,
            "title": "Title",
            "cover_url": "",
            "last_chapter_id": "c1",
            "last_chapter_title": null,
            "last_page": page,
            "last_chapter_done": done,
            "updated_at": "2026-01-02T03:04:05Z",
        }))
        .expect("a valid item")
    }

    #[test]
    fn pruning_drops_rows_that_left() {
        let selected: HashSet<EntryKey> = keys(&[("a", "1"), ("a", "2"), ("b", "1")])
            .into_iter()
            .collect();
        let present = keys(&[("a", "1"), ("b", "1"), ("c", "9")]);

        let live = prune_selection(&selected, present);

        assert_eq!(live, keys(&[("a", "1"), ("b", "1")]).into_iter().collect());
    }

    #[test]
    fn pruning_an_empty_list_clears_everything() {
        let selected: HashSet<EntryKey> = keys(&[("a", "1")]).into_iter().collect();
        assert!(prune_selection(&selected, Vec::new()).is_empty());
    }

    #[test]
    fn toggling_adds_and_removes_in_bulk() {
        let mut selected = HashSet::new();

        toggle_keys(&mut selected, keys(&[("a", "1"), ("a", "2")]), true);
        assert_eq!(selected.len(), 2);

        toggle_keys(&mut selected, keys(&[("a", "1"), ("z", "0")]), false);
        assert_eq!(selected, keys(&[("a", "2")]).into_iter().collect());
    }

    #[test]
    fn grouping_keeps_arrival_order_and_joins_split_runs() {
        let items = vec![
            ("today", 1),
            ("today", 2),
            ("week", 3),
            ("today", 4),
            ("month", 5),
        ];

        let groups = group_entries_by(items, |(bucket, _)| {
            (bucket.to_string(), bucket.to_uppercase())
        });

        let shape: Vec<(&str, &str, Vec<i32>)> = groups
            .iter()
            .map(|group| {
                (
                    group.key.as_str(),
                    group.heading.as_str(),
                    group.entries.iter().map(|(_, n)| *n).collect(),
                )
            })
            .collect();

        assert_eq!(
            shape,
            vec![
                ("today", "TODAY", vec![1, 2, 4]),
                ("week", "WEEK", vec![3]),
                ("month", "MONTH", vec![5]),
            ]
        );
    }

    #[test]
    fn grouping_nothing_is_no_groups() {
        let groups = group_entries_by(Vec::<i32>::new(), |_| (String::new(), String::new()));
        assert!(groups.is_empty());
    }

    #[test]
    fn rows_key_on_source_and_series() {
        assert_eq!(
            key_of(&item("src", "m/1", false, 0)),
            ("src".into(), "m/1".into())
        );
    }

    #[test]
    fn resume_label_counts_pages_from_one() {
        assert_eq!(resume_label(&item("s", "m", false, 0)), "Page 1");
        assert_eq!(resume_label(&item("s", "m", false, 41)), "Page 42");
        assert_eq!(resume_label(&item("s", "m", true, 41)), "Finished");
    }

    #[test]
    fn timestamps_reach_the_date_helpers_in_milliseconds() {
        assert_eq!(
            updated_millis(&item("s", "m", false, 0)),
            1_767_323_045_000.0
        );
    }
}
