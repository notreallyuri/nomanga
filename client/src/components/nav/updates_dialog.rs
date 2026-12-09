use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use nomanga_dto::library::{
    EntryRef, LibraryUpdate, RefreshFailure, RefreshScope, UpdateChapter,
};
use phosphor_leptos::{
    ARROW_CLOCKWISE, ARROW_LEFT, CHECK, CHECK_CIRCLE, Icon, IconWeight, SPARKLE, STOP_CIRCLE,
    WARNING_CIRCLE,
};

use crate::components::manga::CoverImage;
use crate::components::nav::progress_parts::{DialogBody, EmptyState, HeadlineProgress};
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::dialog::*;
use crate::components::source_icon::SourceIcon;
use crate::routes::paths::{manga_path, read_path};
use crate::services::library::Library;
use crate::services::sources::Sources;
use std::collections::{HashMap, HashSet};

/// One line of "what the run is on now". Kept by the caller rather than derived
/// from progress, because progress only ever reports the series in hand -- the
/// ones already done are gone from it.
#[derive(Clone, PartialEq)]
pub struct LogEntry {
    pub done: u32,
    pub title: String,
}

#[component]
pub fn UpdatesDialog(
    open: RwSignal<bool>,
    #[prop(into)] log: Signal<Vec<LogEntry>>,
) -> impl IntoView {
    let library = Library::expect();

    let updates = Signal::derive(move || library.updates.get().unwrap_or_default());
    let running =
        Signal::derive(move || library.refreshing.get() || library.progress.get().is_some());
    let percent = library.percent();

    let new_chapters = Signal::derive(move || {
        updates
            .get()
            .iter()
            .map(|update| update.new_count)
            .sum::<i32>()
    });

    // Latched locally so the button reports the request the moment it is made.
    // The backend only stops at the next series boundary, and a button that
    // still says "Stop" until then reads as not having worked.
    let stopping = RwSignal::new(false);

    Effect::new(move |_| {
        if !running.get() {
            stopping.set(false);
        }
    });

    let expanded = RwSignal::new(HashSet::<GroupKey>::new());

    Effect::new(move |_| {
        if !open.get() {
            expanded.update(|set| set.clear());
        }
    });

    let failures = Signal::derive(move || library.failures.get());
    let showing_failures = RwSignal::new(false);

    // A run that fixes everything should not leave the dialog on an empty
    // failure list, and reopening should land on the updates again.
    Effect::new(move |_| {
        if failures.get().is_empty() || !open.get() {
            showing_failures.set(false);
        }
    });

    view! {
        <Dialog open=open>
            <DialogPortal class="sm:max-w-lg">
                <DialogHeader>
                    <Show
                        when=move || showing_failures.get()
                        fallback=|| view! { <DialogTitle>"Library updates"</DialogTitle> }
                    >
                        <div class="flex items-center gap-2">
                            <Button
                                class="-ml-2 shrink-0"
                                size=ButtonSize::Icon
                                variant=ButtonVariant::Ghost
                                attr:aria-label="Back to updates"
                                on_click=Callback::new(move |_| showing_failures.set(false))
                            >
                                <Icon icon=ARROW_LEFT />
                            </Button>
                            <DialogTitle>"Could not be checked"</DialogTitle>
                        </div>
                    </Show>

                    <DialogDescription>
                        {move || {
                            if showing_failures.get() {
                                let count = failures.get().len();
                                let plural = if count == 1 { "y" } else { "ies" };
                                return format!(
                                    "{count} entr{plural} the last run could not reach. They were left unchecked, so the next run tries them again.",
                                );
                            }

                            if running.get() {
                                return "Checking your library for new chapters.".to_owned();
                            }

                            let series = updates.get().len();
                            if series == 0 {
                                return "Everything is up to date.".to_owned();
                            }

                            let chapters = new_chapters.get();
                            let plural = if chapters == 1 { "" } else { "s" };
                            format!("{series} series \u{b7} {chapters} new chapter{plural}")
                        }}
                    </DialogDescription>
                </DialogHeader>

                <Show when=move || running.get()>
                    <HeadlineProgress
                        label=Signal::derive(move || {
                            library
                                .progress
                                .get()
                                .map(|p| p.current_title)
                                .filter(|title| !title.is_empty())
                                .unwrap_or_else(|| "Finishing\u{2026}".to_owned())
                        })
                        detail=Signal::derive(move || {
                            library
                                .progress
                                .get()
                                .map(|p| format!("{}/{}", p.done, p.total))
                                .unwrap_or_default()
                        })
                        percent=percent
                    />
                </Show>

                <DialogBody class="no-scrollbar">
                    {move || {
                        if showing_failures.get() {
                            return view! { <FailureList failures=failures /> }.into_any();
                        }

                        if running.get() {
                            return view! { <RefreshLog log=log /> }.into_any();
                        }

                        let updates = updates.get();
                        if !updates.is_empty() {
                            return view! { <UpdateList updates=updates open=open expanded=expanded /> }.into_any();
                        }

                        view! {
                            <EmptyState
                                icon=view! { <Icon icon=SPARKLE size="28px" /> }.into_any()
                                title="No new chapters"
                                body="Nothing new since the last check. Run another check whenever you like \u{2014} it only asks the sources your library uses."
                            />
                        }
                            .into_any()
                    }}
                </DialogBody>

                <DialogFooter>
                    <Show
                        when=move || { !failures.get().is_empty() && !running.get() }
                    >
                        <Button
                            class="text-destructive"
                            size=ButtonSize::Sm
                            variant=ButtonVariant::Ghost
                            on_click=Callback::new(move |_| {
                                showing_failures.update(|showing| *showing = !*showing)
                            })
                        >
                            <Icon icon=WARNING_CIRCLE />
                            {move || {
                                if showing_failures.get() {
                                    "Back to updates".to_owned()
                                } else {
                                    format!("{} failed", failures.get().len())
                                }
                            }}
                        </Button>
                    </Show>

                    <Show
                        when=move || { showing_failures.get() && !running.get() }
                        fallback=move || {
                            view! {
                                <Button
                                    size=ButtonSize::Sm
                                    variant=ButtonVariant::Ghost
                                    disabled=Signal::derive(move || {
                                        running.get() || updates.get().is_empty()
                                    })
                                    on_click=Callback::new(move |_| library.clear_updates())
                                >
                                    <Icon icon=CHECK_CIRCLE />
                                    "Mark all seen"
                                </Button>
                            }
                        }
                    >
                        <Button
                            size=ButtonSize::Sm
                            on_click=Callback::new(move |_| {
                                let entries = failures
                                    .get_untracked()
                                    .into_iter()
                                    .map(|failure| EntryRef {
                                        source_id: failure.source_id,
                                        manga_id: failure.manga_id,
                                    })
                                    .collect();

                                showing_failures.set(false);
                                library.refresh(RefreshScope::Entries { entries }, true, false);
                            })
                        >
                            <Icon icon=ARROW_CLOCKWISE />
                            "Retry these"
                        </Button>
                    </Show>

                    <Show
                        when=move || running.get()
                        fallback=move || {
                            view! {
                                <Button
                                    size=ButtonSize::Sm
                                    class=move || {
                                        if showing_failures.get() { "hidden" } else { "" }
                                    }
                                    on_click=Callback::new(move |_| {
                                        library.refresh(RefreshScope::All, true, false)
                                    })
                                >
                                    <Icon icon=ARROW_CLOCKWISE />
                                    {move || {
                                        if updates.get().is_empty() {
                                            "Check for updates"
                                        } else {
                                            "Check again"
                                        }
                                    }}
                                </Button>
                            }
                        }
                    >
                        <Button
                            size=ButtonSize::Sm
                            variant=ButtonVariant::Outline
                            disabled=stopping
                            on_click=Callback::new(move |_| {
                                stopping.set(true);
                                library.cancel_refresh();
                            })
                        >
                            <Icon icon=STOP_CIRCLE />
                            {move || if stopping.get() { "Stopping\u{2026}" } else { "Stop" }}
                        </Button>
                    </Show>
                </DialogFooter>
            </DialogPortal>
        </Dialog>
    }
}

/// Newest first, so the series being checked stays at the top rather than
/// running off the bottom of a list that only grows.
#[component]
fn RefreshLog(#[prop(into)] log: Signal<Vec<LogEntry>>) -> impl IntoView {
    view! {
        <Show when=move || !log.get().is_empty()>
            <ul class="min-w-0 space-y-1">
                {move || {
                    log.get()
                        .into_iter()
                        .rev()
                        .enumerate()
                        .map(|(index, entry)| {
                            let in_progress = index == 0;

                            view! {
                                <li class="flex items-center gap-2 text-xs">
                                    <Show
                                        when=move || in_progress
                                        fallback=|| {
                                            view! {
                                                <span class="shrink-0 text-primary">
                                                    <Icon
                                                        icon=CHECK_CIRCLE
                                                        size="14px"
                                                        weight=IconWeight::Fill
                                                    />
                                                </span>
                                            }
                                        }
                                    >
                                        <span class="shrink-0 animate-spin text-muted-foreground">
                                            <Icon icon=ARROW_CLOCKWISE size="14px" />
                                        </span>
                                    </Show>

                                    <span class=if in_progress {
                                        "min-w-0 flex-1 truncate"
                                    } else {
                                        "min-w-0 flex-1 truncate text-muted-foreground"
                                    }>{entry.title.clone()}</span>
                                </li>
                            }
                        })
                        .collect_view()
                }}
            </ul>
        </Show>
    }
}

const PREVIEW_CHAPTERS: usize = 3;

type GroupKey = (String, String);

fn group_updates(mut updates: Vec<LibraryUpdate>) -> Vec<LibraryUpdate> {
    for update in &mut updates {
        update.chapters.sort_by(|a, b| {
            b.number
                .total_cmp(&a.number)
                .then_with(|| b.found_at.cmp(&a.found_at))
        });
    }

    updates.sort_by(|a, b| {
        b.found_at
            .cmp(&a.found_at)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });

    updates
}

fn chapter_label(chapter: &UpdateChapter) -> String {
    if chapter.title.is_empty() {
        format!("Chapter {}", chapter.number)
    } else {
        chapter.title.clone()
    }
}

#[component]
fn UpdateList(
    updates: Vec<LibraryUpdate>,
    open: RwSignal<bool>,
    expanded: RwSignal<HashSet<GroupKey>>,
) -> impl IntoView {
    let navigate = StoredValue::new(use_navigate());
    let sources = Sources::expect();
    sources.ensure_loaded();

    let go = Callback::new(move |path: String| {
        open.set(false);
        navigate.with_value(|navigate| navigate(&path, Default::default()));
    });

    view! {
        <ul class="min-w-0 space-y-4">
            {group_updates(updates)
                .into_iter()
                .map(|update| {
                    view! {
                        <li>
                            <UpdateGroup update=update go=go expanded=expanded sources=sources />
                        </li>
                    }
                })
                .collect_view()}
        </ul>
    }
}

#[component]
fn UpdateGroup(
    update: LibraryUpdate,
    go: Callback<String>,
    expanded: RwSignal<HashSet<GroupKey>>,
    sources: Sources,
) -> impl IntoView {
    let library = Library::expect();

    let key: GroupKey = (update.source_id.clone(), update.manga_id.clone());
    let manga_path = manga_path(&update.source_id, &update.manga_id);

    let source_name = {
        let source_id = update.source_id.clone();
        Signal::derive(move || {
            sources
                .rows
                .get()
                .and_then(|rows| {
                    rows.into_iter()
                        .find(|row| row.info.id == source_id)
                        .map(|row| row.info.name)
                })
                .unwrap_or_else(|| source_id.clone())
        })
    };

    let total = update.chapters.len();
    let collapsible = total > PREVIEW_CHAPTERS + 1;
    let hidden = total.saturating_sub(PREVIEW_CHAPTERS);

    let is_expanded = {
        let key = key.clone();
        Signal::derive(move || expanded.with(|set| set.contains(&key)))
    };

    let toggle = {
        let key = key.clone();
        move |_| {
            expanded.update(|set| {
                if !set.remove(&key) {
                    set.insert(key.clone());
                }
            })
        }
    };

    let source_id = StoredValue::new(update.source_id.clone());
    let manga_id = StoredValue::new(update.manga_id.clone());
    let chapters = StoredValue::new(update.chapters.clone());

    let mark_read = Callback::new(move |chapter_ids: Vec<String>| {
        library.mark_chapters_read(source_id.get_value(), manga_id.get_value(), chapter_ids);
    });

    let count_label = {
        let plural = if update.new_count == 1 { "" } else { "s" };
        format!("{} new chapter{plural}", update.new_count)
    };

    view! {
        <section class="min-w-0">
            <div class="flex items-center gap-3 rounded-md p-1.5">
                <a
                    href=manga_path.clone()
                    class="group flex min-w-0 flex-1 items-center gap-3 rounded-md transition-colors hover:bg-muted"
                    on:click=move |ev: leptos::ev::MouseEvent| {
                        if ev.ctrl_key() || ev.meta_key() {
                            return;
                        }
                        ev.prevent_default();
                        go.run(manga_path.clone());
                    }
                >
                    <CoverImage
                        source_id=update.source_id.clone()
                        url=update.cover_url.clone()
                        class="h-14 w-10 shrink-0 rounded-sm object-cover"
                        icon_size=14
                    />

                    <div class="min-w-0 flex-1">
                        <p class="truncate font-medium text-sm">{update.title.clone()}</p>
                        <p class="truncate text-muted-foreground text-xs">
                            {move || source_name.get()} " \u{b7} " {count_label.clone()}
                        </p>
                    </div>
                </a>

                <Button
                    class="shrink-0"
                    size=ButtonSize::Icon
                    variant=ButtonVariant::Ghost
                    attr:aria-label="Mark all chapters read"
                    attr:title="Mark all read"
                    on_click=Callback::new(move |_| {
                        mark_read
                            .run(
                                chapters
                                    .with_value(|chapters| {
                                        chapters.iter().map(|c| c.chapter_id.clone()).collect()
                                    }),
                            )
                    })
                >
                    <Icon icon=CHECK />
                </Button>
            </div>

            <ul class="mt-1 min-w-0 space-y-0.5 pl-[3.25rem]">
                {move || {
                    let limit = if collapsible && !is_expanded.get() { PREVIEW_CHAPTERS } else { total };

                    chapters
                        .get_value()
                        .into_iter()
                        .take(limit)
                        .map(|chapter| {
                            let path = read_path(
                                &source_id.get_value(),
                                &manga_id.get_value(),
                                &chapter.chapter_id,
                            );
                            let label = chapter_label(&chapter);
                            let chapter_id = chapter.chapter_id.clone();

                            view! {
                                <li class="flex min-w-0 items-center gap-1">
                                    <a
                                        href=path.clone()
                                        class="min-w-0 flex-1 truncate rounded-md px-1.5 py-1 text-sm transition-colors hover:bg-muted"
                                        on:click=move |ev: leptos::ev::MouseEvent| {
                                            if ev.ctrl_key() || ev.meta_key() {
                                                return;
                                            }
                                            ev.prevent_default();
                                            go.run(path.clone());
                                        }
                                    >
                                        {label}
                                    </a>

                                    <Button
                                        class="size-6 shrink-0 text-muted-foreground"
                                        size=ButtonSize::Icon
                                        variant=ButtonVariant::Ghost
                                        attr:aria-label="Mark read"
                                        attr:title="Mark read"
                                        on_click=Callback::new(move |_| {
                                            mark_read.run(vec![chapter_id.clone()])
                                        })
                                    >
                                        <Icon icon=CHECK size="14px" />
                                    </Button>
                                </li>
                            }
                        })
                        .collect_view()
                }}
            </ul>

            <Show when=move || collapsible>
                <Button
                    class="mt-0.5 ml-[3.25rem] text-muted-foreground"
                    size=ButtonSize::Sm
                    variant=ButtonVariant::Ghost
                    on_click=Callback::new(toggle.clone())
                >
                    {move || {
                        if is_expanded.get() {
                            "Show less".to_owned()
                        } else {
                            format!("Show {hidden} more")
                        }
                    }}
                </Button>
            </Show>
        </section>
    }
}

/// Grouped by source, because that is almost always what a batch of failures
/// has in common -- one source rate limiting, going down or losing its parser
/// takes every series on it with it, and a flat list of thirty titles hides
/// that they are all the same problem.
#[component]
fn FailureList(#[prop(into)] failures: Signal<Vec<RefreshFailure>>) -> impl IntoView {
    let sources = Sources::expect();
    sources.ensure_loaded();

    let groups = Signal::derive(move || {
        let rows = sources.rows.get().unwrap_or_default();

        let mut order: Vec<String> = Vec::new();
        let mut grouped: HashMap<String, Vec<RefreshFailure>> = HashMap::new();

        for failure in failures.get() {
            grouped
                .entry(failure.source_id.clone())
                .or_insert_with(|| {
                    order.push(failure.source_id.clone());
                    Vec::new()
                })
                .push(failure);
        }

        order
            .into_iter()
            .filter_map(|source_id| {
                let items = grouped.remove(&source_id)?;
                let info = rows.iter().find(|row| row.info.id == source_id);

                Some((
                    source_id.clone(),
                    // A source can be uninstalled between the run and the
                    // dialog, so its own id is the fallback name.
                    info.map(|row| row.info.name.clone()).unwrap_or(source_id),
                    info.and_then(|row| row.info.icon_url.clone()),
                    items,
                ))
            })
            .collect::<Vec<_>>()
    });

    view! {
        <div class="space-y-4">
            {move || {
                groups
                    .get()
                    .into_iter()
                    .map(|(_, name, icon_url, items)| {
                        let count = items.len();

                        view! {
                            <section>
                                <div class="mb-1 flex items-center gap-2">
                                    <SourceIcon
                                        url=icon_url
                                        name=name.clone()
                                        class="size-4 shrink-0"
                                        icon_size=10
                                    />
                                    <h3 class="min-w-0 flex-1 truncate font-medium text-sm">
                                        {name}
                                    </h3>
                                    <span class="shrink-0 text-muted-foreground text-xs tabular-nums">
                                        {count}
                                    </span>
                                </div>

                                <ul class="min-w-0 space-y-1">
                                    {items
                                        .into_iter()
                                        .map(|failure| {
                                            let error = failure.error.clone();
                                            let hover = failure.error.clone();

                                            view! {
                                                <li class="min-w-0 rounded-md px-1.5 py-1">
                                                    <p class="truncate text-sm">{failure.title}</p>
                                                    <p
                                                        class="truncate text-destructive text-xs"
                                                        title=hover
                                                    >
                                                        {error}
                                                    </p>
                                                </li>
                                            }
                                        })
                                        .collect_view()}
                                </ul>
                            </section>
                        }
                    })
                    .collect_view()
            }}
        </div>
    }
}
