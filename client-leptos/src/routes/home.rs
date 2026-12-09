use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::use_navigate;
use nocomponents::cn;
use nomanga_dto::history::ContinueReadingItem;
use nomanga_dto::library::{CategoryFilter, LibraryUpdate};
use phosphor_leptos::{ARROW_RIGHT, BOOK, BOOK_OPEN, BOOKS, COMPASS, Icon, IconWeight, PLAY};

use crate::components::brand::SketchRule;
use crate::components::browse::{ScrollRow, ScrollRowItem};
use crate::components::manga::{CoverImage, MangaCard, cover_class};
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::context_menu::*;
use crate::components::nc::skeleton::Skeleton;
use crate::components::source_icon::SourceIcon;
use crate::routes::paths::{browse_source_path, manga_path, read_path};
use crate::services::history::History;
use crate::services::image::source_image_url;
use crate::services::library::{Library, list_library};
use crate::services::settings::SettingsStore;
use crate::services::sources::Sources;

const RESUME_LIMIT: i32 = 15;
const RECENT_LIMIT: usize = 18;

#[component]
pub fn HomePage() -> impl IntoView {
    let history = History::expect();
    let library = Library::expect();
    let settings = SettingsStore::expect();
    let appearance = settings.appearance();

    history.ensure_loaded(RESUME_LIMIT);
    library.refresh_updates();

    // Home speaks for the whole library, so it reads the unfiltered list
    // itself. Going through the store would mean overwriting the category the
    // library page is filtered to, and losing it for the trip back.
    let entries = RwSignal::new(None::<Vec<nomanga_dto::library::LibraryItem>>);
    spawn_local(async move {
        if let Ok(items) = list_library(CategoryFilter::All, None).await {
            entries.set(Some(items));
        }
    });

    let compact = Signal::derive(move || appearance.get().compact_mode);
    // The store keeps the longest list any screen asked for -- History's 100 once
    // it has been opened -- so the row takes its own share of it.
    let resuming = Signal::derive(move || {
        let mut items = history.resuming.get().unwrap_or_default();
        items.truncate(RESUME_LIMIT as usize);
        items
    });

    let recent = Signal::derive(move || {
        entries
            .get()
            .unwrap_or_default()
            .into_iter()
            .take(RECENT_LIMIT)
            .collect::<Vec<_>>()
    });

    let updates = Signal::derive(move || library.updates.get().unwrap_or_default());

    let loading =
        Signal::derive(move || history.resuming.get().is_none() && entries.get().is_none());

    // Only an answered-and-empty library is an empty home; a library still in
    // flight would flash the welcome screen on every cold start.
    let nothing_yet = Signal::derive(move || {
        entries.get().is_some_and(|items| items.is_empty())
            && history.resuming.get().is_some_and(|items| items.is_empty())
    });

    view! {
        <Show
            when=move || nothing_yet.get()
            fallback=move || {
                view! {
                    <div class="relative isolate h-full overflow-y-auto">
                        <div
                            aria-hidden="true"
                            class="bg-manga-tone pointer-events-none absolute inset-x-0 top-0 -z-10 h-56"
                        />
                        <div class=move || {
                            cn!("px-6 py-6", if compact.get() { "space-y-6" } else { "space-y-8" })
                        }>
                            <div>
                                <h1 class="font-heading font-semibold text-2xl">"Home"</h1>
                                <SketchRule />
                            </div>

                            <Show when=move || loading.get()>
                                <HomeSkeleton compact=compact />
                            </Show>

                            {move || {
                                resuming
                                    .get()
                                    .first()
                                    .map(|item| view! { <ResumeHero item=item.clone() /> })
                            }}

                            <Show when=move || { resuming.get().len() > 1 }>
                                <Section title="Continue reading">
                                    <Row compact=compact>
                                        {move || {
                                            resuming
                                                .get()
                                                .into_iter()
                                                .skip(1)
                                                .map(|item| view! { <ResumeCard item=item /> })
                                                .collect_view()
                                        }}
                                    </Row>
                                </Section>
                            </Show>

                            <Show when=move || !loading.get()>
                                <Section
                                    title="Updates"
                                    action=Callback::new(move |_: ()| {
                                        view! { <LibraryLink /> }.into_any()
                                    })
                                    show_action=Signal::derive(move || !updates.get().is_empty())
                                >
                                    <Show
                                        when=move || { !updates.get().is_empty() }
                                        fallback=|| {
                                            view! {
                                                <p class="text-muted-foreground text-sm">
                                                    "No new chapters. Updates you have not read yet show up here."
                                                </p>
                                            }
                                        }
                                    >
                                        <Row compact=compact>
                                            {move || {
                                                updates
                                                    .get()
                                                    .into_iter()
                                                    .map(|update| view! { <UpdateCard update=update /> })
                                                    .collect_view()
                                            }}
                                        </Row>
                                    </Show>
                                </Section>
                            </Show>

                            <Show when=move || { !recent.get().is_empty() }>
                                <Section title="Recently added">
                                    <Row compact=compact>
                                        {move || {
                                            recent
                                                .get()
                                                .into_iter()
                                                .map(|item| {
                                                    view! {
                                                        <Card compact=compact>
                                                            <MangaCard
                                                                source_id=item.source_id
                                                                manga_id=item.manga_id
                                                                title=item.title
                                                                cover_url=item.cover_url
                                                            />
                                                        </Card>
                                                    }
                                                })
                                                .collect_view()
                                        }}
                                    </Row>
                                </Section>
                            </Show>
                        </div>
                    </div>
                }
            }
        >
            <EmptyHome />
        </Show>
    }
}

fn card_width(compact: bool) -> &'static str {
    if compact { "w-28" } else { "w-36" }
}

#[component]
fn Row(#[prop(into)] compact: Signal<bool>, children: Children) -> impl IntoView {
    view! {
        <ScrollRow content_class=Signal::derive(move || {
            cn!("grid-rows-1 justify-start", if compact.get() { "gap-x-3" } else { "gap-x-4" })
                .to_string()
        })>{children()}</ScrollRow>
    }
}

#[component]
fn Card(#[prop(into)] compact: Signal<bool>, children: Children) -> impl IntoView {
    view! {
        <ScrollRowItem class=Signal::derive(move || {
            card_width(compact.get()).to_owned()
        })>{children()}</ScrollRowItem>
    }
}

#[component]
fn Section(
    #[prop(into)] title: String,
    #[prop(optional)] action: Option<Callback<(), AnyView>>,
    #[prop(default = Signal::stored(true), into)] show_action: Signal<bool>,
    children: Children,
) -> impl IntoView {
    let appearance = SettingsStore::expect().appearance();
    let compact = Signal::derive(move || appearance.get().compact_mode);

    view! {
        <section class="min-w-0">
            <div class=move || {
                cn!(
                    "flex items-baseline justify-between gap-4",
                    if compact.get() { "mb-2" } else { "mb-3" },
                )
            }>
                <h2 class=move || {
                    cn!("font-bold font-heading", if compact.get() { "text-lg" } else { "text-xl" })
                }>{title}</h2>

                {action
                    .map(|action| {
                        view! {
                            <Show when=move || show_action.get()>{move || action.run(())}</Show>
                        }
                    })}
            </div>
            {children()}
        </section>
    }
}

#[component]
fn LibraryLink() -> impl IntoView {
    let navigate = use_navigate();

    view! {
        <Button
            size=ButtonSize::Sm
            variant=ButtonVariant::Ghost
            on_click=Callback::new(move |_| navigate("/library", Default::default()))
        >
            "Library"
            <Icon icon=ARROW_RIGHT />
        </Button>
    }
}

fn resume_label(item: &ContinueReadingItem) -> String {
    let chapter = item
        .last_chapter_title
        .clone()
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| "this chapter".to_owned());

    if item.last_chapter_done {
        format!("Finished {chapter}")
    } else {
        format!("{chapter} \u{b7} page {}", item.last_page + 1)
    }
}

fn resume_path(item: &ContinueReadingItem) -> String {
    read_path(&item.source_id, &item.manga_id, &item.last_chapter_id)
}

/// The cover doubles as the backdrop: blurred, scaled and faded behind a
/// gradient, so the hero picks up the series' own colour without a palette
/// extraction pass.
#[component]
fn ResumeHero(item: ContinueReadingItem) -> impl IntoView {
    let appearance = SettingsStore::expect().appearance();
    let navigate = use_navigate();
    let entry = StoredValue::new(item);

    let backdrop =
        entry.with_value(|item| source_image_url(&item.source_id, &item.cover_url, true));
    let has_backdrop = !backdrop.is_empty();

    let cover_style = Signal::derive(move || appearance.get().cover_style);

    view! {
        <section class="group manga-panel relative isolate flex min-w-0 items-center gap-5 overflow-hidden rounded-[calc(var(--radius)*1.1)] p-5">
            <div
                aria-hidden="true"
                class="bg-manga-tone pointer-events-none absolute inset-0 -z-10 opacity-70"
            />
            <Show when=move || has_backdrop>
                <img
                    src=backdrop.clone()
                    alt=""
                    aria-hidden="true"
                    class="pointer-events-none absolute inset-0 -z-10 h-full w-full scale-125 object-cover opacity-50 blur-2xl"
                />
                <div
                    aria-hidden="true"
                    class="pointer-events-none absolute inset-0 -z-10 bg-linear-to-r from-card via-card/80 to-card/40"
                />
            </Show>

            <a
                href=entry.with_value(|item| manga_path(&item.source_id, &item.manga_id))
                class=move || {
                    cn!(
                        "relative block w-24 shrink-0 overflow-hidden sm:w-28 aspect-2/3",
                        cover_class(cover_style.get()),
                    )
                }
                on:click={
                    let navigate = navigate.clone();
                    move |ev: leptos::ev::MouseEvent| {
                        if ev.ctrl_key() || ev.meta_key() {
                            return;
                        }
                        ev.prevent_default();
                        let path = entry
                            .with_value(|item| manga_path(&item.source_id, &item.manga_id));
                        navigate(&path, Default::default());
                    }
                }
            >
                <CoverImage
                    source_id=entry.with_value(|item| item.source_id.clone())
                    url=entry.with_value(|item| item.cover_url.clone())
                    alt=entry.with_value(|item| item.title.clone())
                    class="h-full w-full object-cover transition-transform duration-300 group-hover:scale-105"
                />
            </a>

            <div class="min-w-0 flex-1">
                <p class="font-medium font-mono text-primary text-xs italic">
                    {entry
                        .with_value(|item| {
                            if item.last_chapter_done { "Up next" } else { "Continue reading" }
                        })}
                </p>
                <p class="mt-1 truncate font-heading font-semibold text-xl">
                    {entry.with_value(|item| item.title.clone())}
                </p>
                <p class="mt-1 truncate text-muted-foreground text-sm">
                    {entry.with_value(resume_label)}
                </p>

                <div class="mt-4 flex flex-wrap items-center gap-2">
                    <Button
                        size=ButtonSize::Sm
                        class="shadow-[2px_2px_0_var(--panel-shadow)]"
                        on_click=Callback::new({
                            let navigate = navigate.clone();
                            move |_| {
                                navigate(
                                    &entry.with_value(resume_path),
                                    Default::default(),
                                );
                            }
                        })
                    >
                        <Icon icon=PLAY weight=IconWeight::Fill />
                        "Resume"
                    </Button>

                    <Button
                        size=ButtonSize::Sm
                        class="shadow-[2px_2px_0_var(--panel-shadow)]"
                        variant=ButtonVariant::Outline
                        on_click=Callback::new({
                            let navigate = navigate.clone();
                            move |_| {
                                let path = entry
                                    .with_value(|item| manga_path(&item.source_id, &item.manga_id));
                                navigate(&path, Default::default());
                            }
                        })
                    >
                        <Icon icon=BOOK />
                        "Go to Manga"
                    </Button>
                </div>
            </div>
        </section>
    }
}

#[component]
fn ResumeCard(item: ContinueReadingItem) -> impl IntoView {
    let appearance = SettingsStore::expect().appearance();
    let navigate = use_navigate();
    let entry = StoredValue::new(item);

    let compact = Signal::derive(move || appearance.get().compact_mode);
    let cover_style = Signal::derive(move || appearance.get().cover_style);
    let show_titles = Signal::derive(move || appearance.get().show_titles);

    let go = {
        let navigate = navigate.clone();
        move |path: String| navigate(&path, Default::default())
    };
    let go = StoredValue::new(go);

    view! {
        <ContextMenu>
            <ContextMenuTrigger class=move || {
                cn!("group block shrink-0 snap-start", card_width(compact.get()))
            }>
                <a
                    href=entry.with_value(resume_path)
                    on:click=move |ev: leptos::ev::MouseEvent| {
                        if ev.ctrl_key() || ev.meta_key() {
                            return;
                        }
                        ev.prevent_default();
                        go.with_value(|go| go(entry.with_value(resume_path)));
                    }
                >
                    <div class=move || {
                        cn!(
                            "relative block overflow-hidden aspect-2/3 bg-muted",
                            cover_class(cover_style.get()),
                        )
                    }>
                        <CoverImage
                            source_id=entry.with_value(|item| item.source_id.clone())
                            url=entry.with_value(|item| item.cover_url.clone())
                            alt=entry.with_value(|item| item.title.clone())
                            class="h-full w-full object-cover transition-transform duration-300 group-hover:scale-105"
                        />
                        <div class="absolute inset-x-0 bottom-0 flex items-center gap-1 bg-linear-to-t from-black/85 to-transparent p-1.5 pt-4">
                            <span class="text-white">
                                <Icon icon=PLAY size="12px" weight=IconWeight::Fill />
                            </span>
                            <span class="text-white text-xs">"Resume"</span>
                        </div>
                    </div>

                    <Show when=move || show_titles.get()>
                        <p class="mt-1.5 line-clamp-2 text-sm leading-tight">
                            {entry.with_value(|item| item.title.clone())}
                        </p>
                    </Show>

                    <p class="mt-0.5 line-clamp-1 text-muted-foreground text-xs">
                        {entry.with_value(resume_label)}
                    </p>
                </a>
            </ContextMenuTrigger>

            <ContextMenuPortal>
                <ContextMenuContent>
                    <ContextMenuItem on_click=Callback::new(move |_| {
                        go.with_value(|go| go(entry.with_value(resume_path)));
                    })>
                        <Icon icon=BOOK_OPEN />
                        "Read"
                    </ContextMenuItem>
                    <ContextMenuItem on_click=Callback::new(move |_| {
                        let path = entry
                            .with_value(|item| manga_path(&item.source_id, &item.manga_id));
                        go.with_value(|go| go(path));
                    })>
                        <Icon icon=BOOK />
                        "Go to Manga"
                    </ContextMenuItem>
                </ContextMenuContent>
            </ContextMenuPortal>
        </ContextMenu>
    }
}

#[component]
fn UpdateCard(update: LibraryUpdate) -> impl IntoView {
    let appearance = SettingsStore::expect().appearance();
    let compact = Signal::derive(move || appearance.get().compact_mode);

    let caption = if update.latest_chapter_title.is_empty() {
        format!("Chapter {}", update.latest_number)
    } else {
        update.latest_chapter_title.clone()
    };

    let count = update.new_count;
    let badge: ChildrenFn = std::sync::Arc::new(move || {
        view! {
            <span class="rounded-full bg-primary px-1.5 py-0.5 font-medium text-primary-foreground text-xs tabular-nums shadow">
                {format!("{count} new")}
            </span>
        }
        .into_any()
    });

    view! {
        <div class=move || { cn!("shrink-0 snap-start", card_width(compact.get())) }>
            <MangaCard
                source_id=update.source_id
                manga_id=update.manga_id
                title=update.title
                cover_url=update.cover_url
                badge=Some(badge)
            />
            <p class="mt-1 line-clamp-1 text-muted-foreground text-xs">{caption}</p>
        </div>
    }
}

#[component]
fn HomeSkeleton(#[prop(into)] compact: Signal<bool>) -> impl IntoView {
    view! {
        <div class=move || { if compact.get() { "space-y-6" } else { "space-y-8" } }>
            <Skeleton class="h-[8.5rem] w-full rounded-xl" />
            {(0..2)
                .map(|_| {
                    view! {
                        <div>
                            <Skeleton class=move || {
                                cn!("h-6 w-40", if compact.get() { "mb-2" } else { "mb-3" })
                            } />
                            <div class=move || {
                                cn!(
                                    "grid grid-flow-col grid-rows-1 overflow-hidden pb-2",
                                    if compact.get() { "gap-x-3" } else { "gap-x-4" },
                                )
                            }>
                                {(0..12)
                                    .map(|_| {
                                        view! {
                                            <div class=move || {
                                                cn!("shrink-0", card_width(compact.get()))
                                            }>
                                                <Skeleton class="aspect-2/3 w-full" />
                                            </div>
                                        }
                                    })
                                    .collect_view()}
                            </div>
                        </div>
                    }
                })
                .collect_view()}
        </div>
    }
}

#[component]
fn EmptyHome() -> impl IntoView {
    let sources = Sources::expect();
    let navigate = StoredValue::new(use_navigate());

    let enabled = Signal::derive(move || {
        sources
            .rows
            .get()
            .unwrap_or_default()
            .into_iter()
            .filter(|row| row.preference.enabled)
            .take(6)
            .map(|row| row.info)
            .collect::<Vec<_>>()
    });

    view! {
        <div class="flex h-full flex-col items-center justify-center gap-5 p-6 text-center">
            <span class="text-muted-foreground">
                <Icon icon=BOOKS size="44px" />
            </span>

            <div>
                <p class="font-heading font-semibold text-lg">"Welcome to nomanga"</p>
                <p class="mt-1 max-w-sm text-muted-foreground text-sm">
                    "Add series from Browse to build your library \u{2014} your reading, updates, and recent additions show up here."
                </p>
            </div>

            <Show
                when=move || { !enabled.get().is_empty() }
                fallback=move || {
                    view! {
                        <Button on_click=Callback::new(move |_| {
                            navigate.with_value(|go| go("/browse", Default::default()));
                        })>
                            <Icon icon=COMPASS />
                            "Browse sources"
                        </Button>
                    }
                }
            >
                <div class="flex max-w-lg flex-wrap items-center justify-center gap-2">
                    {move || {
                        enabled
                            .get()
                            .into_iter()
                            .map(|info| {
                                let path = browse_source_path(&info.id);
                                let target = path.clone();

                                view! {
                                    <a
                                        href=path
                                        class="flex items-center gap-2 rounded-lg border border-border bg-card py-1.5 pr-3 pl-2 text-sm transition-colors hover:border-foreground/20 hover:bg-muted"
                                        on:click=move |ev: leptos::ev::MouseEvent| {
                                            if ev.ctrl_key() || ev.meta_key() {
                                                return;
                                            }
                                            ev.prevent_default();
                                            navigate.with_value(|go| go(&target, Default::default()));
                                        }
                                    >
                                        <SourceIcon
                                            url=info.icon_url.clone()
                                            name=info.name.clone()
                                            class="size-5".to_owned()
                                            icon_size=12
                                        />
                                        {info.name.clone()}
                                    </a>
                                }
                            })
                            .collect_view()
                    }}
                </div>
            </Show>
        </div>
    }
}
