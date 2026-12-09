use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_params_map};
use nocomponents::cn;
use nocomponents::deps::leptos_node_ref::AnyNodeRef;
use phosphor_leptos::{ARROW_LEFT, BOOK_OPEN, CARET_DOWN, Icon, SLIDERS_HORIZONTAL};

use crate::components::library::library_action::LibraryAction;
use crate::components::manga::CoverImage;
use crate::components::manga::chapter_table::ChapterTable;
use crate::components::nc::badge::{Badge, BadgeVariant};
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::skeleton::Skeleton;
use crate::components::reader::override_dialog::ReaderOverrideDialog;
use crate::routes::paths::{browse_source_path, read_path};
use crate::services::history::MangaHistory;
use crate::services::manga::{MangaDetails, status_label};

#[component]
pub fn MangaPage() -> impl IntoView {
    let params = use_params_map();

    // Keyed on the route params so navigating between two series inside the
    // page tears the old state down instead of showing it under the new title.
    let entry = Signal::derive(move || {
        params.with(|params| {
            (
                params.get("source_id").unwrap_or_default(),
                params.get("manga_id").unwrap_or_default(),
            )
        })
    });

    view! {
        {move || {
            let (source_id, manga_id) = entry.get();
            view! { <Details source_id=source_id manga_id=manga_id /> }
        }}
    }
}

#[component]
fn Details(source_id: String, manga_id: String) -> impl IntoView {
    let navigate = use_navigate();
    let details = MangaDetails::load(source_id.clone(), manga_id.clone());
    let history = MangaHistory::load(source_id.clone(), manga_id.clone());

    let entry = StoredValue::new((source_id, manga_id));

    // Retrace rather than guess a parent: the browse page keeps its query,
    // filters and section in the URL, so popping restores the exact list the
    // viewer was looking at. The source is the fallback for a cold entry with
    // nothing to pop -- it is fixed for the route, unlike library membership,
    // which can change while the page is open.
    let go_back = move |_| {
        let history = window().history().ok();
        let can_pop = history
            .as_ref()
            .and_then(|history| history.length().ok())
            .is_some_and(|length| length > 1);

        if can_pop && let Some(history) = history {
            let _ = history.back();
            return;
        }

        let (source_id, _) = entry.get_value();
        navigate(&browse_source_path(&source_id), Default::default());
    };

    let chapters = Signal::derive(move || details.chapters.get().unwrap_or_default());
    let title = Signal::derive(move || {
        details
            .manga
            .get()
            .map(|manga| manga.title)
            .unwrap_or_default()
    });

    let read_count = Signal::derive(move || {
        history
            .read
            .get()
            .map(|read| read.len())
            .unwrap_or_default()
    });

    // Whatever the viewer left off on, or the oldest chapter for a series they
    // have never opened -- which is where a manga is meant to be started.
    let start_chapter = Signal::derive(move || {
        let list = chapters.get();

        if let Some(resume) = history.resume_chapter_id()
            && list.iter().any(|chapter| chapter.id == resume)
        {
            return Some(resume);
        }

        list.iter()
            .min_by(|a, b| {
                a.number
                    .partial_cmp(&b.number)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|chapter| chapter.id.clone())
    });

    view! {
        <div class="flex h-full flex-col overflow-hidden lg:flex-row">
            <aside class="min-h-0 shrink-0 overflow-y-auto border-border p-6 lg:w-96 lg:border-r xl:w-[26rem]">
                <Button
                    class="mb-3 -ml-2"
                    size=ButtonSize::Sm
                    variant=ButtonVariant::Ghost
                    on_click=Callback::new(go_back)
                >
                    <Icon icon=ARROW_LEFT />
                    "Back"
                </Button>

                {move || {
                    if let Some(err) = details.manga_error.get() {
                        return view! { <p class="text-destructive text-sm">{err}</p> }.into_any();
                    }

                    let Some(manga) = details.manga.get() else {
                        return view! { <AsideSkeleton /> }.into_any();
                    };

                    view! {
                        <AsideBody
                            manga=manga
                            entry=entry
                            chapters=chapters
                            history=history
                            read_count=read_count
                            start_chapter=start_chapter
                        />
                    }
                        .into_any()
                }}
            </aside>

            <div class="flex min-h-0 min-w-0 flex-1 flex-col p-6">
                {move || {
                    if let Some(err) = details.chapters_error.get() {
                        return view! { <p class="text-destructive text-sm">{err}</p> }.into_any();
                    }

                    if details.chapters.get().is_none() {
                        return view! { <Skeleton class="h-full" /> }.into_any();
                    }

                    let (source_id, manga_id) = entry.get_value();

                    view! {
                        <ChapterTable
                            source_id=source_id
                            manga_id=manga_id
                            manga_title=title
                            chapters=chapters
                            history=history
                        />
                    }
                        .into_any()
                }}
            </div>
        </div>
    }
}

#[component]
fn AsideBody(
    manga: nomanga_core::data::manga::Manga,
    entry: StoredValue<(String, String)>,
    #[prop(into)] chapters: Signal<Vec<nomanga_core::data::chapter::Chapter>>,
    history: MangaHistory,
    #[prop(into)] read_count: Signal<usize>,
    #[prop(into)] start_chapter: Signal<Option<String>>,
) -> impl IntoView {
    let navigate = use_navigate();
    let reader_open = RwSignal::new(false);
    let (source_id, _) = entry.get_value();

    let status = status_label(&manga.status).to_owned();
    let author = manga.author.join(", ");
    let artist = manga.artist.join(", ");
    let tags = manga.tags.clone();
    let description = manga.description.clone();
    let cover_url = manga.cover_url.clone();
    let title = manga.title.clone();

    view! {
        <CoverImage
            source_id=source_id
            url=cover_url
            alt=title.clone()
            class="mx-auto aspect-2/3 w-48 rounded-lg border border-ink/35 object-cover shadow-[5px_5px_0_var(--panel-shadow)] lg:w-full lg:max-w-none"
            icon_size=32
        />

        <h1 class="mt-4 text-balance font-bold font-heading text-2xl leading-tight">{title}</h1>

        <div class="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 text-muted-foreground text-sm">
            <Badge variant=BadgeVariant::Secondary>{status}</Badge>
            <Show when=move || { !chapters.get().is_empty() }>
                <span class="font-mono text-xs tabular-nums">
                    {move || { format!("{} / {} read", read_count.get(), chapters.get().len()) }}
                </span>
            </Show>
        </div>

        <div class="mt-4 flex flex-col gap-2">
            <Button
                class="w-full shadow-[2px_2px_0_var(--panel-shadow)]"
                disabled=Signal::derive(move || start_chapter.get().is_none())
                on_click=Callback::new({
                    let navigate = navigate.clone();
                    move |_| {
                        let Some(chapter_id) = start_chapter.get_untracked() else {
                            return;
                        };
                        let (source_id, manga_id) = entry.get_value();
                        navigate(
                            &read_path(&source_id, &manga_id, &chapter_id),
                            Default::default(),
                        );
                    }
                })
            >
                <Icon icon=BOOK_OPEN />
                {move || {
                    if history.resume_chapter_id().is_some() {
                        "Continue reading"
                    } else {
                        "Start reading"
                    }
                }}
            </Button>

            <LibraryAction
                source_id=entry.with_value(|(source_id, _)| source_id.clone())
                manga_id=entry.with_value(|(_, manga_id)| manga_id.clone())
                manga=manga
                chapter_count=Signal::derive(move || {
                    let total = chapters.get().len();
                    (total > 0).then_some(total as i32)
                })
            />

            <Button
                class="w-full"
                variant=ButtonVariant::Ghost
                on_click=Callback::new(move |_| reader_open.set(true))
            >
                <Icon icon=SLIDERS_HORIZONTAL />
                "Reader settings"
            </Button>
        </div>

        <ReaderOverrideDialog
            source_id=entry.with_value(|(source_id, _)| source_id.clone())
            manga_id=entry.with_value(|(_, manga_id)| manga_id.clone())
            open=reader_open
        />

        <div class="mt-5 space-y-2 text-sm">
            {(!author.is_empty()).then(|| view! { <DetailField label="Author" value=author /> })}
            {(!artist.is_empty()).then(|| view! { <DetailField label="Artist" value=artist /> })}
        </div>

        {(!tags.is_empty())
            .then(|| {
                view! {
                    <div class="mt-4 flex flex-wrap gap-2">
                        {tags
                            .into_iter()
                            .map(|tag| {
                                view! {
                                    <Badge variant=BadgeVariant::Secondary>{tag.label}</Badge>
                                }
                            })
                            .collect_view()}
                    </div>
                }
            })}

        {(!description.is_empty()).then(|| view! { <Description text=description /> })}
    }
}

#[component]
fn DetailField(label: &'static str, value: String) -> impl IntoView {
    view! {
        <div class="flex gap-2">
            <span class="shrink-0 pt-0.5 font-mono text-muted-foreground text-xs italic">{label}</span>
            <span class="min-w-0">{value}</span>
        </div>
    }
}

/// The toggle only appears when the text is actually cut off, which is a
/// measurement -- the clamp is six lines of whatever the font resolves to, not
/// a character count that could be checked up front.
#[component]
fn Description(text: String) -> impl IntoView {
    let node = AnyNodeRef::new();
    let expanded = RwSignal::new(false);
    let clamped = RwSignal::new(false);

    Effect::new(move |_| {
        let Some(element) = node.get() else {
            return;
        };

        clamped.set(element.scroll_height() > element.client_height());
    });

    view! {
        <div class="mt-5">
            <p
                node_ref=node
                class=move || {
                    cn!(
                        "whitespace-pre-line text-muted-foreground text-sm leading-relaxed",
                        if expanded.get() { "" } else { "line-clamp-6" },
                    )
                }
            >
                {text}
            </p>

            <Show when=move || clamped.get()>
                <Button
                    class="mt-1 h-auto p-0"
                    size=ButtonSize::Sm
                    variant=ButtonVariant::Link
                    on_click=Callback::new(move |_| {
                        expanded.update(|value| *value = !*value);
                    })
                >
                    {move || if expanded.get() { "Show less" } else { "Show more" }}
                    <span class=move || {
                        cn!("transition-transform", if expanded.get() { "rotate-180" } else { "" })
                    }>
                        <Icon icon=CARET_DOWN />
                    </span>
                </Button>
            </Show>
        </div>
    }
}

#[component]
fn AsideSkeleton() -> impl IntoView {
    view! {
        <div class="space-y-3">
            <Skeleton class="mx-auto aspect-2/3 w-48 rounded-lg lg:w-full" />
            <Skeleton class="h-8 w-3/4" />
            <Skeleton class="h-5 w-1/3" />
            <Skeleton class="h-9 w-full" />
            <Skeleton class="h-20 w-full" />
        </div>
    }
}
