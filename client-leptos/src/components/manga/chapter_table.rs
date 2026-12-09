use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::use_navigate;
use nocomponents::cn;
use nocomponents::utils::types::Align;
use nomanga_core::data::chapter::Chapter;
use phosphor_leptos::{
    ARROW_DOWN, ARROW_UP, CARET_DOUBLE_LEFT, CARET_DOUBLE_RIGHT, CARET_LEFT, CARET_RIGHT,
    CHECK_CIRCLE, CIRCLE, CIRCLE_NOTCH, DOTS_THREE_VERTICAL, DOWNLOAD_SIMPLE, Icon, IconWeight,
    MAGNIFYING_GLASS, TRASH, X,
};
use std::collections::HashSet;

use crate::components::nc::badge::Badge;
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::checkbox::Checkbox;
use crate::components::nc::dropdown_menu::*;
use crate::components::nc::input::Input;
use crate::components::nc::select::*;
use crate::components::nc::table::*;
use crate::routes::paths::read_path;
use crate::services::downloads::{
    DownloadState, DownloadTarget, Downloads, downloaded_chapter_ids,
};
use crate::services::history::MangaHistory;

const PAGE_SIZES: [usize; 4] = [25, 50, 100, 200];
const DEFAULT_PAGE_SIZE: usize = 50;

#[derive(Clone, Copy)]
struct TableState {
    filter: RwSignal<String>,
    descending: RwSignal<bool>,
    page: RwSignal<usize>,
    page_size: RwSignal<usize>,
    selection: RwSignal<HashSet<String>>,
    /// Where a shift-click range starts. Cleared with the selection, so "up to
    /// here" never reaches back into a selection the user already dismissed.
    anchor: RwSignal<Option<String>>,
}

impl TableState {
    fn new() -> Self {
        Self {
            filter: RwSignal::new(String::new()),
            descending: RwSignal::new(true),
            page: RwSignal::new(0),
            page_size: RwSignal::new(DEFAULT_PAGE_SIZE),
            selection: RwSignal::new(HashSet::new()),
            anchor: RwSignal::new(None),
        }
    }

    fn clear_selection(&self) {
        self.selection.update(HashSet::clear);
        self.anchor.set(None);
    }

    fn select(&self, ids: impl IntoIterator<Item = String>) {
        self.selection.update(|set| set.extend(ids));
    }
}

fn matches(chapter: &Chapter, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }

    let needle = needle.to_lowercase();

    chapter.title.to_lowercase().contains(&needle)
        || chapter
            .scanlator
            .as_deref()
            .is_some_and(|by| by.to_lowercase().contains(&needle))
        || chapter.number.to_string().contains(&needle)
}

fn upload_label(raw: &str) -> String {
    // Sources hand back whatever their site prints. An ISO date is worth
    // shortening; anything else is passed through as written rather than
    // guessed at.
    match raw.split_once('T') {
        Some((date, _)) if date.len() == 10 => date.to_owned(),
        _ => raw.to_owned(),
    }
}

#[component]
pub fn ChapterTable(
    #[prop(into)] source_id: String,
    #[prop(into)] manga_id: String,
    #[prop(into)] manga_title: Signal<String>,
    #[prop(into)] chapters: Signal<Vec<Chapter>>,
    history: MangaHistory,
) -> impl IntoView {
    let downloads = Downloads::expect();
    let entry = StoredValue::new((source_id, manga_id));
    let state = TableState::new();

    let downloaded = RwSignal::new(HashSet::<String>::new());
    let reload_downloaded = move || {
        let (source_id, manga_id) = entry.get_value();
        spawn_local(async move {
            if let Ok(ids) = downloaded_chapter_ids(&source_id, &manga_id).await {
                downloaded.set(ids.into_iter().collect());
            }
        });
    };

    reload_downloaded();

    // A chapter finishing downloading is what makes the on-disk list stale, and
    // the queue reports that for batches this page never started.
    Effect::new(move |_| {
        downloads.items.track();
        reload_downloaded();
    });

    let ordered = Signal::derive(move || {
        let needle = state.filter.get();
        let descending = state.descending.get();

        let mut rows = chapters
            .get()
            .into_iter()
            .filter(|chapter| matches(chapter, &needle))
            .collect::<Vec<_>>();

        rows.sort_by(|a, b| {
            let ordering = a
                .number
                .partial_cmp(&b.number)
                .unwrap_or(std::cmp::Ordering::Equal);

            if descending {
                ordering.reverse()
            } else {
                ordering
            }
        });

        rows
    });

    let ordered_ids =
        Memo::new(move |_| ordered.get().into_iter().map(|c| c.id).collect::<Vec<_>>());

    let page_count = Memo::new(move |_| {
        let size = state.page_size.get().max(1);
        ordered.get().len().div_ceil(size).max(1)
    });

    // Narrowing the list can strand the viewer past the end of it.
    Effect::new(move |_| {
        let last = page_count.get().saturating_sub(1);
        if state.page.get() > last {
            state.page.set(last);
        }
    });

    let visible = Signal::derive(move || {
        let size = state.page_size.get().max(1);
        let start = state.page.get() * size;

        ordered
            .get()
            .into_iter()
            .skip(start)
            .take(size)
            .collect::<Vec<_>>()
    });

    // Ordered by what is on screen rather than by set iteration, so "the first
    // selected chapter" means the topmost one.
    let selected_ids = Memo::new(move |_| {
        let selection = state.selection.get();
        ordered_ids
            .get()
            .into_iter()
            .filter(|id| selection.contains(id))
            .collect::<Vec<_>>()
    });

    let select_above = Callback::new(move |id: String| {
        let ids = ordered_ids.get_untracked();
        if let Some(at) = ids.iter().position(|other| *other == id) {
            state.select(ids[..=at].to_vec());
        }
    });

    let select_below = Callback::new(move |id: String| {
        let ids = ordered_ids.get_untracked();
        if let Some(at) = ids.iter().position(|other| *other == id) {
            state.select(ids[at..].to_vec());
        }
    });

    let select_range_to = Callback::new(move |id: String| {
        let ids = ordered_ids.get_untracked();
        let to = ids.iter().position(|other| *other == id);
        let from = state
            .anchor
            .get_untracked()
            .and_then(|anchor| ids.iter().position(|other| *other == anchor));

        match (to, from) {
            (Some(to), Some(from)) => {
                let (start, end) = if from <= to { (from, to) } else { (to, from) };
                state.select(ids[start..=end].to_vec());
            }
            _ => {
                state.select([id.clone()]);
                state.anchor.set(Some(id));
            }
        }
    });

    let mark_previous = Callback::new(move |number: f32| {
        let ids = chapters
            .get_untracked()
            .into_iter()
            .filter(|chapter| chapter.number < number)
            .map(|chapter| chapter.id)
            .collect::<Vec<_>>();

        history.mark(ids, true);
    });

    let queue = move |ids: Vec<String>| {
        let (source_id, manga_id) = entry.get_value();
        let on_disk = downloaded.get_untracked();
        let all = chapters.get_untracked();

        // Queued oldest first however the table is sorted: the queue is strictly
        // first-in-first-out, so taking the visible order would work a
        // "download everything" run backwards from the newest chapter.
        let mut targets = all
            .into_iter()
            .filter(|chapter| ids.contains(&chapter.id) && !on_disk.contains(&chapter.id))
            .collect::<Vec<_>>();

        targets.sort_by(|a, b| {
            a.number
                .partial_cmp(&b.number)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let targets = targets
            .into_iter()
            .map(|chapter| DownloadTarget {
                chapter_id: chapter.id,
                title: chapter.title,
            })
            .collect::<Vec<_>>();

        downloads.queue(source_id, manga_id, manga_title.get_untracked(), targets);
        state.clear_selection();
    };

    view! {
        <div class="flex min-h-0 flex-1 flex-col gap-3">
            <Toolbar
                state=state
                page_count=page_count
                selected_ids=selected_ids
                first_selected_read=Signal::derive(move || {
                    selected_ids.get().first().is_some_and(|id| history.is_read(id))
                })
                on_mark=Callback::new(move |read: bool| {
                    history.mark(selected_ids.get_untracked(), read);
                    state.clear_selection();
                })
                on_download=Callback::new(move |_: ()| queue(selected_ids.get_untracked()))
            />

            <div class="min-h-0 flex-1 overflow-y-auto rounded-md border border-border">
                <Table>
                    <TableHeader>
                        <TableRow>
                            <TableHead class="w-10">
                                <SelectAll state=state visible=visible />
                            </TableHead>
                            <TableHead>"Chapter"</TableHead>
                            <TableHead class="w-20" />
                            <TableHead class="w-28">"Uploaded"</TableHead>
                            <TableHead class="w-11" />
                            <TableHead class="w-10" />
                        </TableRow>
                    </TableHeader>
                    <TableBody>
                        <For
                            each=move || visible.get()
                            key=|chapter| chapter.id.clone()
                            children=move |chapter| {
                                view! {
                                    <ChapterRow
                                        chapter=chapter
                                        entry=entry
                                        manga_title=manga_title
                                        state=state
                                        history=history
                                        downloaded=downloaded
                                        select_above=select_above
                                        select_below=select_below
                                        select_range_to=select_range_to
                                        mark_previous=mark_previous
                                        on_download=Callback::new(move |id: String| queue(vec![id]))
                                    />
                                }
                            }
                        />
                    </TableBody>
                </Table>

                <Show when=move || ordered.get().is_empty()>
                    <p class="p-6 text-center text-muted-foreground text-sm">
                        {move || {
                            if state.filter.with(String::is_empty) {
                                "No chapters yet."
                            } else {
                                "No chapters match that filter."
                            }
                        }}
                    </p>
                </Show>
            </div>
        </div>
    }
}

/// Reflects the visible page rather than the whole list: it is the page the
/// click acts on, so it is also what the box has to report.
#[component]
fn SelectAll(state: TableState, visible: Signal<Vec<Chapter>>) -> impl IntoView {
    let checked = RwSignal::new(false);

    let all_selected = Signal::derive(move || {
        let rows = visible.get();
        !rows.is_empty()
            && state
                .selection
                .with(|set| rows.iter().all(|chapter| set.contains(&chapter.id)))
    });

    // Both directions are guarded: `set` notifies even when the value is
    // unchanged, so an unguarded pair of mirrored effects drives itself forever.
    Effect::new(move |_| {
        let on = all_selected.get();
        if checked.get_untracked() != on {
            checked.set(on);
        }
    });

    Effect::new(move |_| {
        let on = checked.get();
        if on == all_selected.get_untracked() {
            return;
        }

        let ids = visible
            .get_untracked()
            .into_iter()
            .map(|chapter| chapter.id)
            .collect::<Vec<_>>();

        state.selection.update(|set| {
            for id in ids {
                if on {
                    set.insert(id);
                } else {
                    set.remove(&id);
                }
            }
        });
    });

    view! { <Checkbox checked=checked attr:aria-label="Select all" /> }
}

#[component]
fn ChapterRow(
    chapter: Chapter,
    entry: StoredValue<(String, String)>,
    #[prop(into)] manga_title: Signal<String>,
    state: TableState,
    history: MangaHistory,
    downloaded: RwSignal<HashSet<String>>,
    select_above: Callback<String>,
    select_below: Callback<String>,
    select_range_to: Callback<String>,
    mark_previous: Callback<f32>,
    on_download: Callback<String>,
) -> impl IntoView {
    let row = StoredValue::new(chapter);
    let id = row.with_value(|chapter| chapter.id.clone());

    let is_read = {
        let id = id.clone();
        Signal::derive(move || history.is_read(&id))
    };
    let is_resume = {
        let id = id.clone();
        Signal::derive(move || history.resume_chapter_id().as_deref() == Some(id.as_str()))
    };
    let selected = {
        let id = id.clone();
        Signal::derive(move || state.selection.with(|set| set.contains(&id)))
    };

    let checked = RwSignal::new(selected.get_untracked());

    Effect::new(move |_| {
        let on = selected.get();
        if checked.get_untracked() != on {
            checked.set(on);
        }
    });

    Effect::new({
        let id = id.clone();
        move |_| {
            let on = checked.get();
            if on == selected.get_untracked() {
                return;
            }

            let id = id.clone();
            state.selection.update(|set| {
                if on {
                    set.insert(id.clone());
                } else {
                    set.remove(&id);
                }
            });

            if on {
                state.anchor.set(Some(id));
            }
        }
    });

    let navigate = use_navigate();
    let (source_id, manga_id) = entry.get_value();
    let href = read_path(&source_id, &manga_id, &id);
    let target = href.clone();

    view! {
        <TableRow selected=selected>
            <TableCell>
                <Checkbox checked=checked attr:aria-label="Select chapter" />
            </TableCell>

            <TableCell>
                <a
                    href=href.clone()
                    class="block min-w-0"
                    on:click=move |ev: leptos::ev::MouseEvent| {
                        if ev.ctrl_key() || ev.meta_key() {
                            return;
                        }
                        ev.prevent_default();
                        navigate(&target, Default::default());
                    }
                >
                    <p class=move || {
                        cn!(
                            "truncate font-medium text-sm",
                            if is_read.get() { "text-muted-foreground" } else { "" },
                            if is_resume.get() { "text-primary" } else { "" },
                        )
                    }>{row.with_value(|chapter| chapter.title.clone())}</p>
                    {row
                        .with_value(|chapter| chapter.scanlator.clone())
                        .map(|by| {
                            view! { <p class="truncate text-muted-foreground text-xs">{by}</p> }
                        })}
                </a>
            </TableCell>

            <TableCell>
                {move || {
                    if is_resume.get()
                        && let Some(page) = history.resume_page()
                    {
                        return view! { <Badge>{format!("Page {}", page + 1)}</Badge> }.into_any();
                    }

                    if is_read.get() {
                        return view! {
                            <span class="text-muted-foreground">
                                <Icon icon=CHECK_CIRCLE size="18px" weight=IconWeight::Fill />
                            </span>
                        }
                            .into_any();
                    }

                    ().into_any()
                }}
            </TableCell>

            <TableCell class="text-muted-foreground text-xs">
                {row.with_value(|chapter| upload_label(&chapter.upload_date))}
            </TableCell>

            <TableCell>
                <DownloadCell
                    chapter_id=id.clone()
                    entry=entry
                    manga_title=manga_title
                    downloaded=downloaded
                    on_download=on_download
                />
            </TableCell>

            <TableCell>
                <DropdownMenu>
                    <DropdownMenuTrigger
                        size=ButtonSize::Icon
                        variant=ButtonVariant::Ghost
                        attr:aria-label="Chapter actions"
                    >
                        <Icon icon=DOTS_THREE_VERTICAL />
                    </DropdownMenuTrigger>
                    <DropdownMenuPortal>
                        <DropdownMenuContent align=Align::End>
                            <DropdownMenuItem on_click=Callback::new(move |_| {
                                history
                                    .mark(
                                        vec![row.with_value(|chapter| chapter.id.clone())],
                                        !is_read.get_untracked(),
                                    )
                            })>
                                {move || {
                                    if is_read.get() { "Mark as unread" } else { "Mark as read" }
                                }}
                            </DropdownMenuItem>

                            <DropdownMenuSeparator />

                            <DropdownMenuItem on_click=Callback::new(move |_| {
                                select_above.run(row.with_value(|chapter| chapter.id.clone()))
                            })>"Select all above"</DropdownMenuItem>
                            <DropdownMenuItem on_click=Callback::new(move |_| {
                                select_below.run(row.with_value(|chapter| chapter.id.clone()))
                            })>"Select all below"</DropdownMenuItem>
                            <DropdownMenuItem
                                disabled=Signal::derive(move || {
                                    state
                                        .anchor
                                        .get()
                                        .is_none_or(|anchor| {
                                            row.with_value(|chapter| anchor == chapter.id)
                                        })
                                })
                                on_click=Callback::new(move |_| {
                                    select_range_to.run(row.with_value(|chapter| chapter.id.clone()))
                                })
                            >
                                "Select up to here"
                            </DropdownMenuItem>

                            <DropdownMenuSeparator />

                            <DropdownMenuItem on_click=Callback::new(move |_| {
                                mark_previous.run(row.with_value(|chapter| chapter.number))
                            })>"Mark previous as read"</DropdownMenuItem>
                        </DropdownMenuContent>
                    </DropdownMenuPortal>
                </DropdownMenu>
            </TableCell>
        </TableRow>
    }
}

#[component]
fn DownloadCell(
    chapter_id: String,
    entry: StoredValue<(String, String)>,
    #[prop(into)] manga_title: Signal<String>,
    downloaded: RwSignal<HashSet<String>>,
    on_download: Callback<String>,
) -> impl IntoView {
    let downloads = Downloads::expect();
    let id = StoredValue::new(chapter_id);
    let _ = manga_title;

    let progress = Signal::derive(move || {
        let (source_id, manga_id) = entry.get_value();
        downloads.progress_for(&source_id, &manga_id, &id.get_value())
    });

    let on_disk = Signal::derive(move || downloaded.with(|set| set.contains(&id.get_value())));

    view! {
        {move || {
            if let Some(progress) = progress.get()
                && progress.active()
            {
                return view! {
                    <div class="flex justify-center" title=progress.label()>
                        <span class="animate-spin text-muted-foreground">
                            <Icon icon=CIRCLE_NOTCH size="16px" />
                        </span>
                    </div>
                }
                    .into_any();
            }

            if on_disk.get() {
                return view! {
                    <Button
                        class="group"
                        size=ButtonSize::Icon
                        variant=ButtonVariant::Ghost
                        attr:aria-label="Delete download"
                        on_click=Callback::new(move |_| {
                            let (source_id, manga_id) = entry.get_value();
                            downloads.delete(source_id, manga_id, vec![id.get_value()]);
                            downloaded.update(|set| {
                                set.remove(&id.get_value());
                            });
                        })
                    >
                        <span class="text-primary group-hover:hidden">
                            <Icon icon=CHECK_CIRCLE weight=IconWeight::Fill />
                        </span>
                        <span class="hidden text-destructive group-hover:block">
                            <Icon icon=TRASH />
                        </span>
                    </Button>
                }
                    .into_any();
            }

            // Only a failure is worth colouring or explaining: a cancelled or
            // since-deleted chapter is just one that can be downloaded again.
            let failure = progress.get().filter(|p| p.state == DownloadState::Failed);
            let failed = failure.is_some();
            let title = failure.map(|p| p.label()).unwrap_or_else(|| "Download".to_owned());

            view! {
                <Button
                    size=ButtonSize::Icon
                    variant=ButtonVariant::Ghost
                    attr:aria-label="Download chapter"
                    attr:title=title
                    on_click=Callback::new(move |_| on_download.run(id.get_value()))
                >
                    <span class=if failed { "text-destructive" } else { "text-muted-foreground" }>
                        <Icon icon=DOWNLOAD_SIMPLE />
                    </span>
                </Button>
            }
                .into_any()
        }}
    }
}

fn page_size_items() -> Vec<(String, String)> {
    PAGE_SIZES
        .iter()
        .map(|size| (size.to_string(), format!("{size} rows")))
        .collect()
}

#[component]
fn Toolbar(
    state: TableState,
    page_count: Memo<usize>,
    selected_ids: Memo<Vec<String>>,
    #[prop(into)] first_selected_read: Signal<bool>,
    on_mark: Callback<bool>,
    on_download: Callback<()>,
) -> impl IntoView {
    let size_value = RwSignal::new(Some(DEFAULT_PAGE_SIZE.to_string()));

    Effect::new(move |_| {
        if let Some(next) = size_value.get().and_then(|raw| raw.parse::<usize>().ok())
            && state.page_size.get_untracked() != next
        {
            state.page_size.set(next);
            state.page.set(0);
        }
    });

    // A filter change re-cuts the pages under the viewer, so it starts over.
    Effect::new(move |_| {
        state.filter.track();
        state.page.set(0);
    });

    let can_previous = Signal::derive(move || state.page.get() > 0);
    let can_next = Signal::derive(move || state.page.get() + 1 < page_count.get());

    view! {
        <div class="space-y-2">
            <div class="flex flex-wrap items-center gap-2">
                <div class="relative min-w-48 flex-1">
                    <span class="absolute top-1/2 left-3 -translate-y-1/2 text-muted-foreground">
                        <Icon icon=MAGNIFYING_GLASS size="14px" />
                    </span>
                    <Input
                        class="h-9 pl-9"
                        model=state.filter
                        attr:placeholder="Filter chapters…"
                        attr:aria-label="Filter chapters"
                    />
                </div>

                <Button
                    size=ButtonSize::Sm
                    variant=ButtonVariant::Outline
                    on_click=Callback::new(move |_| {
                        state.descending.update(|value| *value = !*value);
                    })
                >
                    {move || {
                        if state.descending.get() {
                            view! { <Icon icon=ARROW_DOWN /> }
                        } else {
                            view! { <Icon icon=ARROW_UP /> }
                        }
                    }}
                    {move || {
                        if state.descending.get() { "Newest first" } else { "Oldest first" }
                    }}
                </Button>

                <Select
                    value=size_value
                    class="w-28 shrink-0"
                    items=page_size_items()
                >
                    <SelectTrigger class="h-9 w-full">
                        <SelectValue placeholder="Rows" />
                    </SelectTrigger>
                    <SelectPortal>
                        <SelectContent>
                            {PAGE_SIZES
                                .iter()
                                .map(|size| {
                                    view! {
                                        <SelectItem value=size
                                            .to_string()>{format!("{size} rows")}</SelectItem>
                                    }
                                })
                                .collect_view()}
                        </SelectContent>
                    </SelectPortal>
                </Select>

                <Show when=move || { page_count.get() > 1 }>
                    <div class="flex items-center gap-1">
                        <span class="mr-1 whitespace-nowrap text-muted-foreground text-sm">
                            {move || format!("{} / {}", state.page.get() + 1, page_count.get())}
                        </span>
                        <Button
                            size=ButtonSize::Icon
                            variant=ButtonVariant::Outline
                            disabled=Signal::derive(move || !can_previous.get())
                            attr:aria-label="First page"
                            on_click=Callback::new(move |_| state.page.set(0))
                        >
                            <Icon icon=CARET_DOUBLE_LEFT />
                        </Button>
                        <Button
                            size=ButtonSize::Icon
                            variant=ButtonVariant::Outline
                            disabled=Signal::derive(move || !can_previous.get())
                            attr:aria-label="Previous page"
                            on_click=Callback::new(move |_| {
                                state.page.update(|page| *page = page.saturating_sub(1));
                            })
                        >
                            <Icon icon=CARET_LEFT />
                        </Button>
                        <Button
                            size=ButtonSize::Icon
                            variant=ButtonVariant::Outline
                            disabled=Signal::derive(move || !can_next.get())
                            attr:aria-label="Next page"
                            on_click=Callback::new(move |_| {
                                state.page.update(|page| *page += 1);
                            })
                        >
                            <Icon icon=CARET_RIGHT />
                        </Button>
                        <Button
                            size=ButtonSize::Icon
                            variant=ButtonVariant::Outline
                            disabled=Signal::derive(move || !can_next.get())
                            attr:aria-label="Last page"
                            on_click=Callback::new(move |_| {
                                state.page.set(page_count.get_untracked().saturating_sub(1));
                            })
                        >
                            <Icon icon=CARET_DOUBLE_RIGHT />
                        </Button>
                    </div>
                </Show>
            </div>

            <Show when=move || !selected_ids.get().is_empty()>
                <div class="flex flex-wrap items-center gap-2 rounded-md border border-border bg-muted/40 px-3 py-2">
                    <span class="text-sm">
                        {move || format!("{} selected", selected_ids.get().len())}
                    </span>

                    // The bulk action follows the first selected chapter: a
                    // selection that starts on a read chapter offers to unread
                    // it, and the other way round. One button, no guessing which
                    // of two applies to a mixed selection.
                    <Button
                        size=ButtonSize::Sm
                        on_click=Callback::new(move |_| {
                            on_mark.run(!first_selected_read.get_untracked());
                        })
                    >
                        {move || {
                            if first_selected_read.get() {
                                view! { <Icon icon=CIRCLE /> }
                            } else {
                                view! { <Icon icon=CHECK_CIRCLE weight=IconWeight::Fill /> }
                            }
                        }}
                        {move || {
                            if first_selected_read.get() { "Mark unread" } else { "Mark read" }
                        }}
                    </Button>

                    <Button
                        size=ButtonSize::Sm
                        variant=ButtonVariant::Outline
                        on_click=Callback::new(move |_| on_download.run(()))
                    >
                        <Icon icon=DOWNLOAD_SIMPLE />
                        "Download"
                    </Button>

                    <Button
                        class="ml-auto"
                        size=ButtonSize::Sm
                        variant=ButtonVariant::Ghost
                        on_click=Callback::new(move |_| state.clear_selection())
                    >
                        <Icon icon=X />
                        "Clear"
                    </Button>
                </div>
            </Show>
        </div>
    }
}
