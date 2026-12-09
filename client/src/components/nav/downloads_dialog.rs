use leptos::prelude::*;
use leptos::task::spawn_local;
use nocomponents::cn;
use nomanga_dto::library::CategoryFilter;
use phosphor_leptos::{
    ARROW_CLOCKWISE, ARROW_LEFT, CARET_RIGHT, CHECK_CIRCLE, CIRCLE_NOTCH, CLOCK, DOWNLOAD_SIMPLE,
    Icon, IconWeight, PAUSE, PLAY, PROHIBIT, WARNING_CIRCLE, X,
};
use std::collections::HashMap;

use crate::components::manga::CoverImage;
use crate::components::nav::progress_parts::{
    DialogBody, EmptyState, HeadlineProgress, Stat, StatChips,
};
use crate::components::nc::badge::{Badge, BadgeVariant};
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::dialog::*;
use crate::components::nc::progress::Progress;
use crate::components::settings::SettingsTabs;
use crate::components::settings::context::UISettingsContext;
use crate::services::downloads::{DownloadProgress, DownloadState, DownloadTarget, Downloads};
use crate::services::library::list_library;

/// One series' worth of the queue.
#[derive(Clone)]
struct Group {
    source_id: String,
    manga_id: String,
    manga_title: String,
    items: Vec<DownloadProgress>,
}

fn rank(state: DownloadState) -> u8 {
    match state {
        DownloadState::Downloading => 0,
        DownloadState::Queued => 1,
        DownloadState::Failed => 2,
        DownloadState::Cancelled => 3,
        DownloadState::Done => 4,
    }
}

fn count(items: &[DownloadProgress], state: DownloadState) -> usize {
    items.iter().filter(|item| item.state == state).count()
}

/// Series that are still moving first; within one, whatever is moving first.
/// Keyed on the source as well: a manga id is the source's to choose, and two
/// sources can pick the same one.
fn group_by_manga(items: &[DownloadProgress]) -> Vec<Group> {
    let mut order: Vec<(String, String)> = Vec::new();
    let mut groups: HashMap<(String, String), Group> = HashMap::new();

    for item in items {
        let id = (item.source_id.clone(), item.manga_id.clone());
        let group = groups.entry(id.clone()).or_insert_with(|| {
            order.push(id);
            Group {
                source_id: item.source_id.clone(),
                manga_id: item.manga_id.clone(),
                manga_title: if item.manga_title.is_empty() {
                    "Unknown series".to_owned()
                } else {
                    item.manga_title.clone()
                },
                items: Vec::new(),
            }
        });

        group.items.push(item.clone());
    }

    let mut list: Vec<Group> = order
        .into_iter()
        .filter_map(|id| groups.remove(&id))
        .collect();

    for group in &mut list {
        group.items.sort_by_key(|item| rank(item.state));
    }

    list.sort_by_key(|group| !group.items.iter().any(DownloadProgress::active));
    list
}

/// A downloading chapter counts for the fraction of its pages that have landed,
/// so a long queue moves rather than stepping one whole chapter at a time.
fn percent(items: &[DownloadProgress]) -> u32 {
    if items.is_empty() {
        return 0;
    }

    let sum: f64 = items
        .iter()
        .map(|item| match item.state {
            DownloadState::Done => 1.0,
            DownloadState::Downloading if item.total > 0 => {
                f64::from(item.done) / f64::from(item.total)
            }
            _ => 0.0,
        })
        .sum();

    ((sum / items.len() as f64) * 100.0).round() as u32
}

fn stats(items: &[DownloadProgress]) -> Vec<Stat> {
    vec![
        Stat::new("in progress", items.iter().filter(|i| i.active()).count()),
        Stat::new("done", count(items, DownloadState::Done)),
        Stat::destructive("failed", count(items, DownloadState::Failed)),
        Stat::new("cancelled", count(items, DownloadState::Cancelled)),
    ]
}

fn group_state(items: &[DownloadProgress]) -> DownloadState {
    for state in [
        DownloadState::Downloading,
        DownloadState::Queued,
        DownloadState::Failed,
    ] {
        if items.iter().any(|item| item.state == state) {
            return state;
        }
    }

    if items
        .iter()
        .all(|item| item.state == DownloadState::Cancelled)
    {
        return DownloadState::Cancelled;
    }

    DownloadState::Done
}

/// Covers do not travel with a queue entry, so they are looked up from the two
/// lists that do carry them. Downloads first and library second, so a series
/// still in the library wins on the fresher list -- and one that was removed but
/// is still on disk keeps its cover either way.
fn cover_index(open: RwSignal<bool>) -> Signal<HashMap<String, String>> {
    let downloads = Downloads::expect();
    let library = RwSignal::new(Vec::new());

    Effect::new(move |_| {
        if !open.get() {
            return;
        }

        downloads.ensure_loaded();

        spawn_local(async move {
            if let Ok(items) = list_library(CategoryFilter::All, None).await {
                library.set(items);
            }
        });
    });

    Signal::derive(move || {
        let mut covers = HashMap::new();

        for item in downloads.items.get().unwrap_or_default() {
            if !item.cover_url.is_empty() {
                covers.insert(
                    format!("{}/{}", item.source_id, item.manga_id),
                    item.cover_url,
                );
            }
        }

        for item in library.get() {
            if !item.cover_url.is_empty() {
                covers.insert(
                    format!("{}/{}", item.source_id, item.manga_id),
                    item.cover_url,
                );
            }
        }

        covers
    })
}

#[component]
pub fn DownloadsDialog(open: RwSignal<bool>) -> impl IntoView {
    let downloads = Downloads::expect();
    let covers = cover_index(open);

    let selected = RwSignal::new(None::<(String, String)>);

    // Closing drops the drill-in, so reopening lands on the whole queue rather
    // than inside whichever series was last looked at.
    Effect::new(move |_| {
        if !open.get() {
            selected.set(None);
        }
    });

    let items = downloads.queued();
    let active = downloads.active_count();
    let groups = Signal::derive(move || group_by_manga(&items.get()));

    let current = Signal::derive(move || {
        selected.get().and_then(|(source_id, manga_id)| {
            groups
                .get()
                .into_iter()
                .find(|group| group.source_id == source_id && group.manga_id == manga_id)
        })
    });

    // Every summary and action follows the drill-in: inside a series they speak
    // for that series, at the top level for the whole queue.
    let scope = Signal::derive(move || match current.get() {
        Some(group) => group.items,
        None => items.get(),
    });

    view! {
        <Dialog open=open>
            <DialogPortal class="sm:max-w-lg">
                <DialogHeader>
                    {move || match current.get() {
                        Some(group) => {
                            let key = format!("{}/{}", group.source_id, group.manga_id);
                            let done = count(&group.items, DownloadState::Done);
                            let total = group.items.len();

                            view! {
                                <div class="flex items-center gap-2">
                                    <Button
                                        class="-ml-2 shrink-0"
                                        size=ButtonSize::Icon
                                        variant=ButtonVariant::Ghost
                                        attr:aria-label="Back to all downloads"
                                        on_click=Callback::new(move |_| selected.set(None))
                                    >
                                        <Icon icon=ARROW_LEFT />
                                    </Button>

                                    <CoverImage
                                        source_id=group.source_id.clone()
                                        url=covers.get().get(&key).cloned().unwrap_or_default()
                                        class="h-10 w-7 shrink-0 rounded-sm object-cover"
                                        icon_size=12
                                    />

                                    <div class="min-w-0 flex-1">
                                        <DialogTitle class="truncate">
                                            {group.manga_title.clone()}
                                        </DialogTitle>
                                        <DialogDescription>
                                            {format!("{done} of {total} chapters saved")}
                                        </DialogDescription>
                                    </div>
                                </div>
                            }
                                .into_any()
                        }
                        None => {
                            view! {
                                <DialogTitle>"Downloads"</DialogTitle>
                                <DialogDescription>
                                    {move || {
                                        let active = active.get();
                                        if active == 0 {
                                            "Chapters saved for offline reading.".to_owned()
                                        } else {
                                            let plural = if active == 1 { "" } else { "s" };
                                            format!("{active} chapter{plural} left in the queue.")
                                        }
                                    }}
                                </DialogDescription>
                            }
                                .into_any()
                        }
                    }}
                </DialogHeader>

                <Show when=move || !items.get().is_empty()>
                    <Summary items=scope />
                </Show>

                <DialogBody>
                    {move || {
                        if items.get().is_empty() {
                            return view! { <DownloadsEmpty open=open /> }.into_any();
                        }

                        if let Some(group) = current.get() {
                            return group
                                .items
                                .into_iter()
                                .map(|item| view! { <ChapterRow item=item /> })
                                .collect_view()
                                .into_any();
                        }

                        view! {
                            <div class="space-y-1">
                                {groups
                                    .get()
                                    .into_iter()
                                    .map(|group| {
                                        let key = format!("{}/{}", group.source_id, group.manga_id);
                                        let cover = covers.get().get(&key).cloned().unwrap_or_default();
                                        let id = (group.source_id.clone(), group.manga_id.clone());

                                        view! {
                                            <MangaRow
                                                group=group
                                                cover_url=cover
                                                on_open=Callback::new(move |_| {
                                                    selected.set(Some(id.clone()))
                                                })
                                            />
                                        }
                                    })
                                    .collect_view()}
                            </div>
                        }
                            .into_any()
                    }}
                </DialogBody>

                <Show when=move || !items.get().is_empty() || downloads.paused.get()>
                    <DialogFooter class="border-border border-t pt-3 sm:items-center sm:justify-start">
                        <QueueControls active=active />
                        <div class="hidden flex-1 sm:block" />
                        <RetryFailed items=scope />
                        <Show when=move || items.get().iter().any(|item| !item.active())>
                            <Button
                                size=ButtonSize::Sm
                                variant=ButtonVariant::Ghost
                                on_click=Callback::new(move |_| downloads.clear_finished())
                            >
                                "Clear finished"
                            </Button>
                        </Show>
                    </DialogFooter>
                </Show>
            </DialogPortal>
        </Dialog>
    }
}

#[component]
fn Summary(#[prop(into)] items: Signal<Vec<DownloadProgress>>) -> impl IntoView {
    let downloads = Downloads::expect();

    let label = Signal::derive(move || {
        if downloads.paused.get() {
            return "Paused \u{2014} finishing the current chapter".to_owned();
        }

        let downloading: Vec<DownloadProgress> = items
            .get()
            .into_iter()
            .filter(|item| item.state == DownloadState::Downloading)
            .collect();

        match downloading.as_slice() {
            [] => "Nothing in progress".to_owned(),
            [only] => only.title.clone(),
            many => format!("{} chapters downloading", many.len()),
        }
    });

    view! {
        <div class="space-y-2">
            <HeadlineProgress
                label=label
                percent=Signal::derive(move || percent(&items.get()))
            />
            <StatChips stats=Signal::derive(move || stats(&items.get())) />
        </div>
    }
}

#[component]
fn DownloadsEmpty(open: RwSignal<bool>) -> impl IntoView {
    let ui = UISettingsContext::expect();

    let action: ChildrenFn = std::sync::Arc::new(move || {
        view! {
            <Button
                size=ButtonSize::Sm
                variant=ButtonVariant::Outline
                on_click=Callback::new(move |_| {
                    open.set(false);
                    ui.open_at(SettingsTabs::Downloads);
                })
            >
                "Manage saved chapters"
            </Button>
        }
        .into_any()
    });

    view! {
        <EmptyState
            icon=view! { <Icon icon=DOWNLOAD_SIMPLE size="28px" /> }.into_any()
            title="Nothing in the queue"
            body="Download a chapter from a series and its progress shows up here. Chapters already saved live in Settings."
            action=action
        />
    }
}

#[component]
fn QueueControls(#[prop(into)] active: Signal<usize>) -> impl IntoView {
    let downloads = Downloads::expect();
    let paused = downloads.paused;

    view! {
        <Show when=move || { active.get() > 0 || paused.get() }>
            <Button
                size=ButtonSize::Sm
                variant=ButtonVariant::Ghost
                on_click=Callback::new(move |_| downloads.set_paused(!paused.get_untracked()))
            >
                <Show
                    when=move || paused.get()
                    fallback=|| view! { <Icon icon=PAUSE /> }
                >
                    <Icon icon=PLAY />
                </Show>
                {move || if paused.get() { "Resume" } else { "Pause" }}
            </Button>

            <Show when=move || { active.get() > 0 }>
                <Button
                    class="text-destructive"
                    size=ButtonSize::Sm
                    variant=ButtonVariant::Ghost
                    on_click=Callback::new(move |_| downloads.cancel_all())
                >
                    "Cancel all"
                </Button>
            </Show>
        </Show>
    }
}

#[component]
fn RetryFailed(#[prop(into)] items: Signal<Vec<DownloadProgress>>) -> impl IntoView {
    let downloads = Downloads::expect();

    let failed = Signal::derive(move || {
        items
            .get()
            .into_iter()
            .filter(|item| item.state == DownloadState::Failed)
            .collect::<Vec<_>>()
    });

    let retry_all = move |_| {
        for group in group_by_manga(&failed.get_untracked()) {
            let targets = group
                .items
                .iter()
                .map(|item| DownloadTarget {
                    chapter_id: item.chapter_id.clone(),
                    title: item.title.clone(),
                })
                .collect();

            downloads.queue(group.source_id, group.manga_id, group.manga_title, targets);
        }
    };

    view! {
        <Show when=move || !failed.get().is_empty()>
            <Button
                size=ButtonSize::Sm
                variant=ButtonVariant::Ghost
                on_click=Callback::new(retry_all)
            >
                <Icon icon=ARROW_CLOCKWISE />
                {move || format!("Retry {} failed", failed.get().len())}
            </Button>
        </Show>
    }
}

#[component]
fn MangaRow(group: Group, cover_url: String, on_open: Callback<()>) -> impl IntoView {
    let done = count(&group.items, DownloadState::Done);
    let failed = count(&group.items, DownloadState::Failed);
    let total = group.items.len();
    let filled = percent(&group.items);
    let state = group_state(&group.items);

    view! {
        <button
            type="button"
            class="flex w-full items-center gap-3 rounded-md p-2 text-left transition-colors hover:bg-muted/50"
            on:click=move |_| on_open.run(())
        >
            <CoverImage
                source_id=group.source_id.clone()
                url=cover_url
                class="h-12 w-8 shrink-0 rounded-sm object-cover"
                icon_size=12
            />

            <div class="min-w-0 flex-1 space-y-1.5">
                <div class="flex items-center gap-2">
                    <StateIcon state=state />
                    <span class="min-w-0 flex-1 truncate font-medium text-sm">
                        {group.manga_title.clone()}
                    </span>
                    <Show when=move || { failed > 0 }>
                        <Badge variant=BadgeVariant::Destructive>
                            <span class="tabular-nums">{failed}</span>
                            "failed"
                        </Badge>
                    </Show>
                    <span class="shrink-0 text-muted-foreground text-xs tabular-nums">
                        {format!("{done}/{total}")}
                    </span>
                </div>
                <Progress class="h-1" value=Signal::stored(Some(f64::from(filled))) />
            </div>

            <span class="shrink-0 text-muted-foreground">
                <Icon icon=CARET_RIGHT size="14px" />
            </span>
        </button>
    }
}

#[component]
fn ChapterRow(item: DownloadProgress) -> impl IntoView {
    let downloads = Downloads::expect();
    let entry = StoredValue::new(item);

    let state = entry.with_value(|item| item.state);
    let downloading = state == DownloadState::Downloading;
    let active = entry.with_value(DownloadProgress::active);
    let retryable = matches!(state, DownloadState::Failed | DownloadState::Cancelled);

    let retry = move |_| {
        entry.with_value(|item| {
            downloads.queue(
                item.source_id.clone(),
                item.manga_id.clone(),
                item.manga_title.clone(),
                vec![DownloadTarget {
                    chapter_id: item.chapter_id.clone(),
                    title: item.title.clone(),
                }],
            );
        });
    };

    let cancel = move |_| {
        entry.with_value(|item| {
            downloads.cancel(
                item.source_id.clone(),
                item.manga_id.clone(),
                item.chapter_id.clone(),
            );
        });
    };

    view! {
        <div class="flex items-start gap-2 rounded px-1.5 py-1.5 text-sm hover:bg-muted/50">
            <span class="mt-0.5">
                <StateIcon state=state />
            </span>

            <div class="min-w-0 flex-1 space-y-1">
                <div class="flex items-center gap-2">
                    <span class=cn!(
                        "min-w-0 flex-1 truncate",
                        if state == DownloadState::Done { "text-muted-foreground" } else { "" },
                    )>{entry.with_value(|item| item.title.clone())}</span>

                    <Show when=move || downloading>
                        <span class="shrink-0 text-muted-foreground text-xs tabular-nums">
                            {entry.with_value(|item| format!("{}/{}", item.done, item.total))}
                        </span>
                    </Show>
                </div>

                <Show when=move || downloading && entry.with_value(|item| item.total > 0)>
                    <Progress
                        class="h-1"
                        value=Signal::stored(
                            entry
                                .with_value(|item| {
                                    (item.total > 0)
                                        .then(|| {
                                            (f64::from(item.done) / f64::from(item.total) * 100.0)
                                                .round()
                                        })
                                }),
                        )
                    />
                </Show>

                // The reason lived in a hover title before, where nobody found it.
                {entry
                    .with_value(|item| {
                        (item.state == DownloadState::Failed)
                            .then(|| item.error.clone())
                            .flatten()
                            .map(|error| {
                                let hover = error.clone();
                                view! {
                                    <p class="truncate text-destructive text-xs" title=hover>
                                        {error}
                                    </p>
                                }
                            })
                    })}
            </div>

            <Show when=move || retryable>
                <Button
                    class="h-6 shrink-0 gap-1 px-1.5 text-xs"
                    size=ButtonSize::Sm
                    variant=ButtonVariant::Ghost
                    on_click=Callback::new(retry)
                >
                    <Icon icon=ARROW_CLOCKWISE size="12px" />
                    "Retry"
                </Button>
            </Show>

            <Show when=move || active>
                <Button
                    class="h-6 w-6 shrink-0"
                    size=ButtonSize::Icon
                    variant=ButtonVariant::Ghost
                    attr:aria-label=entry.with_value(|item| format!("Cancel {}", item.title))
                    on_click=Callback::new(cancel)
                >
                    <Icon icon=X size="12px" />
                </Button>
            </Show>
        </div>
    }
}

#[component]
fn StateIcon(state: DownloadState) -> impl IntoView {
    match state {
        DownloadState::Queued => view! {
            <span class="shrink-0 text-muted-foreground">
                <Icon icon=CLOCK size="16px" />
            </span>
        }
        .into_any(),
        DownloadState::Downloading => view! {
            <span class="shrink-0 animate-spin text-muted-foreground">
                <Icon icon=CIRCLE_NOTCH size="16px" />
            </span>
        }
        .into_any(),
        DownloadState::Done => view! {
            <span class="shrink-0 text-muted-foreground">
                <Icon icon=CHECK_CIRCLE size="16px" weight=IconWeight::Fill />
            </span>
        }
        .into_any(),
        DownloadState::Failed => view! {
            <span class="shrink-0 text-destructive">
                <Icon icon=WARNING_CIRCLE size="16px" />
            </span>
        }
        .into_any(),
        DownloadState::Cancelled => view! {
            <span class="shrink-0 text-muted-foreground">
                <Icon icon=PROHIBIT size="16px" />
            </span>
        }
        .into_any(),
    }
}

#[cfg(test)]
mod tests {
    use super::group_by_manga;
    use crate::services::downloads::{DownloadProgress, DownloadState};

    fn progress(source_id: &str, manga_id: &str, chapter_id: &str) -> DownloadProgress {
        DownloadProgress {
            source_id: source_id.to_owned(),
            manga_id: manga_id.to_owned(),
            manga_title: format!("{source_id} series"),
            chapter_id: chapter_id.to_owned(),
            title: chapter_id.to_owned(),
            state: DownloadState::Queued,
            done: 0,
            total: 0,
            error: None,
        }
    }

    #[test]
    fn a_shared_manga_id_across_sources_is_two_groups() {
        let groups = group_by_manga(&[
            progress("alpha", "123", "c1"),
            progress("beta", "123", "c1"),
            progress("alpha", "123", "c2"),
        ]);

        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].source_id, "alpha");
        assert_eq!(groups[0].items.len(), 2);
        assert_eq!(groups[1].source_id, "beta");
        assert_eq!(groups[1].items.len(), 1);
    }
}
