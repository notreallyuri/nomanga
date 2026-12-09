use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos::wasm_bindgen::JsCast;
use leptos::web_sys::{HtmlElement, HtmlInputElement, HtmlTextAreaElement};
use leptos_router::NavigateOptions;
use leptos_router::hooks::{use_navigate, use_params_map};
use nocomponents::cn;
use nomanga_core::data::chapter::{Chapter, Page};
use nomanga_dto::settings::reader::{PageLayout, ReaderSettings, ReadingDirection};
use phosphor_leptos::{
    ARROW_LEFT, CARET_LEFT, CARET_RIGHT, CORNERS_IN, CORNERS_OUT, Icon, SLIDERS_HORIZONTAL,
};
use std::collections::HashSet;
use std::time::Duration;

use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::skeleton::Skeleton;
use crate::components::reader::override_dialog::ReaderOverrideDialog;
use crate::components::reader::paged_reader::PagedReader;
use crate::components::reader::paging::{shows_last, step_back, step_forward};
use crate::components::reader::strip_reader::StripReader;
use crate::routes::paths::{manga_path, read_path};
use crate::services::history::{finish_chapter, get_progress, update_progress};
use crate::services::ipc;
use crate::services::reader::{Warmup, effective_settings, resolved_chapter_pages, warm_images};
use crate::services::window::{fullscreen, set_fullscreen_window};

const PROGRESS_DEBOUNCE_MS: u64 = 800;

#[component]
pub fn ReaderPage() -> impl IntoView {
    let params = use_params_map();

    let entry = Signal::derive(move || {
        params.with(|params| {
            (
                params.get("source_id").unwrap_or_default(),
                params.get("manga_id").unwrap_or_default(),
                params.get("chapter_id").unwrap_or_default(),
            )
        })
    });

    // Keyed on the series, not the chapter: the chapter list, the series title
    // and the effective reader settings are all per-series, and paging from one
    // chapter to the next must not send the source three fresh requests for
    // things that have not changed. Only the pages are per-chapter. A memo,
    // because a derived signal would notify on every chapter regardless and
    // rebuild the session with it.
    let series = Memo::new(move |_| {
        let (source_id, manga_id, _) = entry.get();
        (source_id, manga_id)
    });

    let chapter_id = Memo::new(move |_| entry.get().2);

    view! {
        {move || {
            let (source_id, manga_id) = series.get();
            view! { <Session source_id=source_id manga_id=manga_id chapter_id=chapter_id /> }
        }}
    }
}

#[component]
fn Session(
    source_id: String,
    manga_id: String,
    #[prop(into)] chapter_id: Signal<String>,
) -> impl IntoView {
    let navigate = StoredValue::new(use_navigate());
    let entry = StoredValue::new((source_id.clone(), manga_id.clone()));

    let pages = RwSignal::new(None::<(String, Vec<Page>)>);
    let pages_error = RwSignal::new(None::<String>);
    let chapters = RwSignal::new(None::<Vec<Chapter>>);
    let manga_title = RwSignal::new(String::new());
    let settings = RwSignal::new(None::<ReaderSettings>);
    let progress_loaded = RwSignal::new(false);
    let resume_index = RwSignal::new(0usize);

    let index = RwSignal::new(0usize);
    let chrome_visible = RwSignal::new(true);
    let settings_open = RwSignal::new(false);

    // Applied once per chapter, after both the pages and the saved progress are
    // in, so it does not fight the live index the reader is about to report.
    let restored = StoredValue::new(false);

    // Pages for the chapter after this one, fetched ahead of being asked for.
    // One chapter deep: the slot holds a single list, and reaching it is what
    // frees the slot to run again.
    let prefetched = StoredValue::new(None::<(String, Vec<Page>)>);
    let prefetching = StoredValue::new(None::<String>);

    // The chapter already marked read, so lingering on its last page does not
    // post it again. Cleared on load: coming back to one is a fresh read.
    let finished = StoredValue::new(None::<String>);

    // Counts chapter loads. A response belongs to the load that asked for it,
    // and one that lands after another has started, or after the reader is
    // gone, is dropped.
    let load = StoredValue::new(0u64);
    let is_current = move |run: u64, expected: &str| {
        load.try_get_value() == Some(run)
            && chapter_id.try_get_untracked().as_deref() == Some(expected)
    };

    // Everything that describes a position resets with the chapter, and the two
    // per-chapter loads start again.
    Effect::new(move |_| {
        let chapter_id = chapter_id.get();
        let (source_id, manga_id) = entry.get_value();

        load.update_value(|run| *run += 1);
        let run = load.get_value();

        pages.set(None);
        pages_error.set(None);
        index.set(0);
        resume_index.set(0);
        progress_loaded.set(false);
        restored.set_value(false);
        finished.set_value(None);

        let ahead = prefetched
            .get_value()
            .filter(|(id, _)| *id == chapter_id)
            .map(|(_, pages)| pages);

        if let Some(ahead) = ahead {
            // Arrived at the chapter that was read ahead: the pages are already
            // in hand and their images already in the browser cache, so there
            // is nothing to wait for.
            prefetched.set_value(None);
            pages.set(Some((chapter_id.clone(), ahead)));
        } else {
            let (source_id, manga_id, chapter_id) =
                (source_id.clone(), manga_id.clone(), chapter_id.clone());

            spawn_local(async move {
                let result = resolved_chapter_pages(&source_id, &manga_id, &chapter_id).await;

                if !is_current(run, &chapter_id) {
                    return;
                }

                match result {
                    Ok(loaded) => {
                        pages.try_set(Some((chapter_id, loaded)));
                    }
                    Err(err) => {
                        pages_error.try_set(Some(err));
                    }
                }
            });
        }

        // The page to resume at: the saved page if this is the chapter that was
        // left off on and it was not finished, otherwise the top.
        spawn_local(async move {
            let saved = get_progress(&source_id, &manga_id).await;

            if !is_current(run, &chapter_id) {
                return;
            }

            if let Ok(Some(saved)) = saved
                && saved.last_chapter_id == chapter_id
                && !saved.last_chapter_done
            {
                resume_index.try_set(saved.last_page.max(0) as usize);
            }

            progress_loaded.try_set(true);
        });
    });

    {
        let (source_id, manga_id) = entry.get_value();
        spawn_local(async move {
            let args = serde_json::json!({ "sourceId": source_id, "mangaId": manga_id });
            if let Ok(list) = ipc::call::<Vec<Chapter>>("source_chapters", args).await {
                chapters.try_set(Some(list));
            }
        });
    }

    {
        let (source_id, manga_id) = entry.get_value();
        spawn_local(async move {
            let args = serde_json::json!({ "sourceId": source_id, "mangaId": manga_id });
            if let Ok(manga) =
                ipc::call::<nomanga_core::data::manga::Manga>("source_manga", args).await
            {
                manga_title.try_set(manga.title);
            }
        });
    }

    let load_settings = move || {
        let (source_id, manga_id) = entry.get_value();
        spawn_local(async move {
            let next = effective_settings(&source_id, &manga_id)
                .await
                .unwrap_or_default();

            // A layout switched mid-chapter rebuilds the reader, which should
            // open where this one was rather than where the chapter was resumed.
            let switched = settings
                .try_get_untracked()
                .flatten()
                .is_some_and(|current| current.page_layout != next.page_layout);

            if switched && let Some(at) = index.try_get_untracked() {
                resume_index.try_set(at);
            }

            settings.try_set(Some(next));
        });
    };

    load_settings();

    let total = Signal::derive(move || pages.get().map(|(_, pages)| pages.len()).unwrap_or(0));

    let layout = Memo::new(move |_| {
        settings
            .get()
            .map(|settings| settings.page_layout)
            .unwrap_or_default()
    });
    let rtl = Signal::derive(move || {
        settings
            .get()
            .map(|settings| settings.reading_direction == ReadingDirection::RightToLeft)
            .unwrap_or(false)
    });
    let zoom = Signal::derive(move || {
        settings
            .get()
            .map(|settings| settings.zoom_behavior)
            .unwrap_or_default()
    });
    let zoom_level =
        Signal::derive(move || settings.get().and_then(|settings| settings.zoom_level));

    // Both inputs are read before the guard, not after: a `restored` short
    // circuit would leave the effect with no tracked dependency at all, and it
    // would never run again for the next chapter.
    Effect::new(move |_| {
        let total = total.get();
        let progress_loaded = progress_loaded.get();

        if restored.get_value() || total == 0 || !progress_loaded {
            return;
        }

        restored.set_value(true);

        let resume = resume_index.get_untracked().min(total - 1);
        if resume > 0 {
            index.set(resume);
        }
    });

    // Chapters come back newest first, so the next chapter is the entry before
    // this one in the list.
    let position = Signal::derive(move || {
        let chapter_id = chapter_id.get();
        chapters
            .get()
            .unwrap_or_default()
            .iter()
            .position(|chapter| chapter.id == chapter_id)
    });

    let next_chapter = Signal::derive(move || {
        let list = chapters.get().unwrap_or_default();
        position
            .get()
            .filter(|at| *at > 0)
            .and_then(|at| list.get(at - 1).map(|chapter| chapter.id.clone()))
    });

    let prev_chapter = Signal::derive(move || {
        let list = chapters.get().unwrap_or_default();
        position
            .get()
            .filter(|at| *at + 1 < list.len())
            .and_then(|at| list.get(at + 1).map(|chapter| chapter.id.clone()))
    });

    let chapter_title = Signal::derive(move || {
        let list = chapters.get().unwrap_or_default();
        position
            .get()
            .and_then(|at| list.get(at).map(|chapter| chapter.title.clone()))
            .unwrap_or_default()
    });

    // Which chapters are fully in the browser cache, and which are on their way
    // there. Held as sets because two are in flight at once -- the one being
    // read and the one being read ahead.
    let warmed = RwSignal::new(HashSet::<String>::new());
    let warming = RwSignal::new(HashSet::<String>::new());

    // Only the chapter being read and the one ahead are worth keeping alive;
    // dropping a batch releases its images to the collector. Each is tagged
    // with its chapter so that dropping one part way through can put that
    // chapter back to un-warmed rather than leaving it claimed by a batch that
    // no longer exists.
    let live = StoredValue::new_local(Vec::<(String, Warmup)>::new());

    let start_warmup = move |chapter_id: String, urls: Vec<String>| {
        let known = warmed.with_untracked(|set| set.contains(&chapter_id))
            || warming.with_untracked(|set| set.contains(&chapter_id));

        if urls.is_empty() || known {
            return;
        }

        warming.update(|set| {
            set.insert(chapter_id.clone());
        });

        let done = chapter_id.clone();
        let warmup = warm_images(urls, move || {
            warming.try_update(|set| {
                set.remove(&done);
            });
            warmed.try_update(|set| {
                set.insert(done.clone());
            });
        });

        let mut dropped = Vec::new();

        live.update_value(|batches| {
            batches.push((chapter_id, warmup));
            while batches.len() > 2 {
                dropped.push(batches.remove(0).0);
            }
        });

        warming.update(|set| {
            for chapter_id in dropped {
                set.remove(&chapter_id);
            }
        });
    };

    // The chapter being read is pulled into the cache as a whole, so paging
    // through it never waits on a fetch.
    Effect::new(move |_| {
        let Some((chapter_id, loaded)) = pages.get() else {
            return;
        };

        start_warmup(
            chapter_id,
            loaded.into_iter().map(|page| page.image_url).collect(),
        );
    });

    // Once this chapter is fully cached the reader is no longer competing for
    // bandwidth, which is the moment to go and get the next one. Reading ahead
    // any earlier would slow down the pages actually on screen.
    Effect::new(move |_| {
        let current = chapter_id.get();
        let ready = warmed.with(|set| set.contains(&current));
        let Some(next) = next_chapter.get() else {
            return;
        };

        let held = prefetched.get_value().is_some_and(|(id, _)| id == next)
            || prefetching.get_value().as_deref() == Some(next.as_str());

        if !ready || held {
            return;
        }

        prefetching.set_value(Some(next.clone()));

        let (source_id, manga_id) = entry.get_value();
        spawn_local(async move {
            let result = resolved_chapter_pages(&source_id, &manga_id, &next).await;

            // Moved on far enough to be reading ahead of somewhere else, or gone.
            if prefetching.try_get_value().flatten().as_deref() != Some(next.as_str()) {
                return;
            }

            if let Ok(loaded) = result {
                let urls = loaded
                    .iter()
                    .map(|page| page.image_url.clone())
                    .collect::<Vec<_>>();

                prefetched.set_value(Some((next.clone(), loaded)));
                start_warmup(next.clone(), urls);
            }

            prefetching.set_value(None);
        });
    });

    let mark_finished = move |chapter_id: String, last_page: usize| {
        finished.set_value(Some(chapter_id.clone()));

        let (source_id, manga_id) = entry.get_value();
        spawn_local(async move {
            let _ = finish_chapter(&source_id, &manga_id, &chapter_id, last_page as i32).await;
        });
    };

    // The last page finishes the chapter outright; anything else is written
    // after a pause, so a fast flick through does not post every page it
    // passes. The handle is kept so leaving mid-pause cancels the write rather
    // than filing it against a chapter that is no longer open.
    let pending = StoredValue::new(None::<TimeoutHandle>);

    on_cleanup(move || {
        pending.update_value(|handle| {
            if let Some(handle) = handle.take() {
                handle.clear();
            }
        });
    });

    Effect::new(move |prev: Option<Option<TimeoutHandle>>| {
        if let Some(Some(handle)) = prev {
            handle.clear();
        }
        pending.set_value(None);

        let index = index.get();
        let double = layout.get() == PageLayout::DoublePage;

        // The id the pages came with rather than the one in the URL, which
        // moves first: the position is only ever about what is loaded.
        let loaded = pages.with(|pages| {
            pages
                .as_ref()
                .map(|(chapter_id, pages)| (chapter_id.clone(), pages.len()))
        });

        let Some((chapter_id, total)) = loaded.filter(|(_, total)| *total > 0) else {
            return None;
        };

        let (source_id, manga_id) = entry.get_value();

        if shows_last(index, total, double) {
            if finished.get_value().as_deref() != Some(chapter_id.as_str()) {
                mark_finished(chapter_id, total - 1);
            }
            return None;
        }

        let handle = set_timeout_with_handle(
            move || {
                spawn_local(async move {
                    let _ =
                        update_progress(&source_id, &manga_id, &chapter_id, index as i32, false)
                            .await;
                });
            },
            Duration::from_millis(PROGRESS_DEBOUNCE_MS),
        )
        .ok();

        pending.set_value(handle);
        handle
    });

    // A chapter change only means anything once the chapter in the URL is the
    // one actually loaded. Without this, a keypress during the load falls
    // straight through to the chapter after the one being opened: the chapter
    // list is per-series, so `next_chapter` has already moved on while `total`
    // is still zero. Held down, that walks the whole series -- marking each
    // chapter read as it goes, none of it ever shown. Comparing ids rather
    // than just testing for loaded pages also covers the gap between the URL
    // changing and the pages being cleared for it.
    let chapter_loaded = move || {
        let open = chapter_id.get_untracked();
        pages.with_untracked(|pages| pages.as_ref().is_some_and(|(loaded, _)| *loaded == open))
    };

    // Replace, so paging through chapters keeps a single reader entry in
    // history -- exiting pops back past the whole session, not one chapter.
    let go_to_chapter = move |chapter_id: String| {
        if !chapter_loaded() {
            return;
        }

        let (source_id, manga_id) = entry.get_value();
        let options = NavigateOptions {
            replace: true,
            ..Default::default()
        };

        navigate.with_value(|go| {
            go(
                &read_path(&source_id, &manga_id, &chapter_id),
                options.clone(),
            )
        });
    };

    // Moving on counts the current chapter as read, even if its exact last page
    // was never the active index -- common in vertical scroll.
    let go_to_next_chapter = move || {
        if !chapter_loaded() {
            return;
        }

        let Some(next) = next_chapter.get_untracked() else {
            return;
        };

        let last = total.get_untracked().saturating_sub(1);
        mark_finished(chapter_id.get_untracked(), index.get_untracked().max(last));

        go_to_chapter(next);
    };

    // Paging through chapters replaces this single reader entry, so popping it
    // lands wherever the reader was opened from, with that page's own query and
    // scroll intact. Replacing with the series page instead would leave a second
    // copy of it in the stack and make the next back press look dead.
    let exit = move || {
        let history = window().history().ok();
        let can_pop = history
            .as_ref()
            .and_then(|history| history.length().ok())
            .is_some_and(|length| length > 1);

        if can_pop && let Some(history) = history {
            let _ = history.back();
            return;
        }

        let (source_id, manga_id) = entry.get_value();
        let options = NavigateOptions {
            replace: true,
            ..Default::default()
        };

        navigate.with_value(|go| go(&manga_path(&source_id, &manga_id), options.clone()));
    };

    let advance = move || {
        let double = layout.get_untracked() == PageLayout::DoublePage;
        let next = step_forward(index.get_untracked(), total.get_untracked(), double);

        if let Some(next) = next {
            index.set(next);
        } else if next_chapter.get_untracked().is_some() {
            go_to_next_chapter();
        }
    };

    let retreat = move || {
        let double = layout.get_untracked() == PageLayout::DoublePage;

        if let Some(previous) = step_back(index.get_untracked(), double) {
            index.set(previous);
        } else if let Some(prev) = prev_chapter.get_untracked() {
            go_to_chapter(prev);
        }
    };

    let is_fullscreen = RwSignal::new(false);
    let restore_on_leave = StoredValue::new(false);

    spawn_local(async move {
        let on = fullscreen().await;
        is_fullscreen.try_set(on);
        restore_on_leave.update_value(|restore| *restore = !on);
    });

    // The reader is the only screen that takes the window fullscreen, so it puts
    // it back on the way out -- unless it was already fullscreen on arrival.
    on_cleanup(move || {
        if restore_on_leave.get_value() {
            spawn_local(set_fullscreen_window(false));
        }
    });

    let apply_fullscreen = move |on: bool| {
        is_fullscreen.set(on);
        spawn_local(set_fullscreen_window(on));
    };

    ReaderKeys {
        advance,
        retreat,
        rtl,
        enabled: Signal::derive(move || layout.get() != PageLayout::VerticalScroll),
    }
    .bind();

    FullscreenKeys {
        is_fullscreen,
        apply: apply_fullscreen,
        exit,
        enabled: Signal::derive(move || !settings_open.get()),
    }
    .bind();

    let pages_ready =
        Signal::derive(move || pages.get().map(|(_, pages)| pages).unwrap_or_default());

    let loading = Memo::new(move |_| {
        pages.with(Option::is_none) && pages_error.with(Option::is_none)
            || settings.with(Option::is_none)
    });

    view! {
        {move || {
            if loading.get() {
                return view! {
                    <div class="flex h-full items-center justify-center bg-black">
                        <Skeleton class="h-[80vh] w-[min(60rem,90vw)]" />
                    </div>
                }
                    .into_any();
            }

            if let Some(err) = pages_error.get() {
                return view! {
                    <div class="flex h-full flex-col items-center justify-center gap-4 bg-black text-white">
                        <p class="max-w-md text-center text-sm">{err}</p>
                        <Button
                            variant=ButtonVariant::Secondary
                            on_click=Callback::new(move |_| exit())
                        >
                            <Icon icon=ARROW_LEFT />
                            "Back"
                        </Button>
                    </div>
                }
                    .into_any();
            }

            view! {
                <div class="relative h-full overflow-hidden bg-black">
                    {move || {
                        if layout.get() == PageLayout::VerticalScroll {
                            // Wait for progress so the first scroll lands on the
                            // resume page rather than jumping to it afterwards.
                            if !progress_loaded.get() {
                                return ().into_any();
                            }

                            return view! {
                                <StripReader
                                    pages=pages_ready
                                    zoom=zoom
                                    zoom_level=zoom_level
                                    initial_index=Signal::derive(move || resume_index.get())
                                    on_index_change=Callback::new(move |next: usize| {
                                        index.set(next)
                                    })
                                    on_toggle_chrome=Callback::new(move |_: ()| {
                                        chrome_visible.update(|value| *value = !*value)
                                    })
                                />
                            }
                                .into_any();
                        }

                        view! {
                            <PagedReader
                                pages=pages_ready
                                index=index
                                double=Signal::derive(move || {
                                    layout.get() == PageLayout::DoublePage
                                })
                                rtl=rtl
                                zoom=zoom
                                zoom_level=zoom_level
                                on_advance=Callback::new(move |_: ()| advance())
                                on_retreat=Callback::new(move |_: ()| retreat())
                                on_toggle_chrome=Callback::new(move |_: ()| {
                                    chrome_visible.update(|value| *value = !*value)
                                })
                                on_seek=Callback::new(move |next: usize| index.set(next))
                            />
                        }
                            .into_any()
                    }}

                    <Chrome
                        visible=chrome_visible
                        manga_title=manga_title
                        chapter_title=chapter_title
                        index=index
                        total=total
                        is_fullscreen=is_fullscreen
                        next_chapter=next_chapter
                        prev_chapter=prev_chapter
                        on_exit=Callback::new(move |_: ()| exit())
                        on_go_to_chapter=Callback::new(move |id: String| go_to_chapter(id))
                        on_go_to_next_chapter=Callback::new(move |_: ()| go_to_next_chapter())
                        on_open_settings=Callback::new(move |_: ()| settings_open.set(true))
                        on_toggle_fullscreen=Callback::new(move |_: ()| {
                            apply_fullscreen(!is_fullscreen.get_untracked())
                        })
                    />

                    <ReaderOverrideDialog
                        source_id=entry.with_value(|(source_id, _)| source_id.clone())
                        manga_id=entry.with_value(|(_, manga_id)| manga_id.clone())
                        open=settings_open
                        on_saved=Callback::new(move |_: ()| load_settings())
                    />
                </div>
            }
                .into_any()
        }}
    }
}

#[component]
fn Chrome(
    #[prop(into)] visible: Signal<bool>,
    #[prop(into)] manga_title: Signal<String>,
    #[prop(into)] chapter_title: Signal<String>,
    #[prop(into)] index: Signal<usize>,
    #[prop(into)] total: Signal<usize>,
    #[prop(into)] is_fullscreen: Signal<bool>,
    #[prop(into)] next_chapter: Signal<Option<String>>,
    #[prop(into)] prev_chapter: Signal<Option<String>>,
    on_exit: Callback<()>,
    on_go_to_chapter: Callback<String>,
    on_go_to_next_chapter: Callback<()>,
    on_open_settings: Callback<()>,
    on_toggle_fullscreen: Callback<()>,
) -> impl IntoView {
    view! {
        <header class=move || {
            cn!(
                "absolute inset-x-0 top-0 z-20 flex items-center gap-3 bg-linear-to-b from-black/90 to-transparent p-4 transition-transform duration-200",
                if visible.get() { "" } else { "-translate-y-full" },
            )
        }>
            <Button
                size=ButtonSize::Icon
                variant=ButtonVariant::Ghost
                on_click=Callback::new(move |_| on_exit.run(()))
            >
                <span class="text-white">
                    <Icon icon=ARROW_LEFT />
                </span>
            </Button>

            <div class="min-w-0 flex-1">
                <p class="truncate font-medium text-sm text-white">{move || manga_title.get()}</p>
                <p class="truncate text-white/70 text-xs">{move || chapter_title.get()}</p>
            </div>

            <Button
                size=ButtonSize::Icon
                variant=ButtonVariant::Ghost
                attr:aria-label=move || {
                    if is_fullscreen.get() { "Leave fullscreen (F)" } else { "Fullscreen (F)" }
                }
                on_click=Callback::new(move |_| on_toggle_fullscreen.run(()))
            >
                <span class="text-white">
                    {move || {
                        if is_fullscreen.get() {
                            view! { <Icon icon=CORNERS_IN /> }
                        } else {
                            view! { <Icon icon=CORNERS_OUT /> }
                        }
                    }}
                </span>
            </Button>

            <Button
                size=ButtonSize::Icon
                variant=ButtonVariant::Ghost
                on_click=Callback::new(move |_| on_open_settings.run(()))
            >
                <span class="text-white">
                    <Icon icon=SLIDERS_HORIZONTAL />
                </span>
            </Button>
        </header>

        <footer class=move || {
            cn!(
                "absolute inset-x-0 bottom-0 z-20 flex items-center gap-3 bg-linear-to-t from-black/90 to-transparent p-4 transition-transform duration-200",
                if visible.get() { "" } else { "translate-y-full" },
            )
        }>
            <Button
                size=ButtonSize::Icon
                variant=ButtonVariant::Ghost
                disabled=Signal::derive(move || prev_chapter.get().is_none())
                on_click=Callback::new(move |_| {
                    if let Some(id) = prev_chapter.get_untracked() {
                        on_go_to_chapter.run(id);
                    }
                })
            >
                <span class="text-white">
                    <Icon icon=CARET_LEFT />
                </span>
            </Button>

            <div class="flex-1 text-center text-sm text-white tabular-nums">
                {move || {
                    let total = total.get();
                    if total > 0 {
                        format!("{} / {}", index.get() + 1, total)
                    } else {
                        "\u{2014}".to_owned()
                    }
                }}
            </div>

            <Button
                size=ButtonSize::Icon
                variant=ButtonVariant::Ghost
                disabled=Signal::derive(move || next_chapter.get().is_none())
                on_click=Callback::new(move |_| on_go_to_next_chapter.run(()))
            >
                <span class="text-white">
                    <Icon icon=CARET_RIGHT />
                </span>
            </Button>
        </footer>
    }
}

struct ReaderKeys<A, R>
where
    A: Fn() + Copy + 'static,
    R: Fn() + Copy + 'static,
{
    advance: A,
    retreat: R,
    rtl: Signal<bool>,
    enabled: Signal<bool>,
}

impl<A, R> ReaderKeys<A, R>
where
    A: Fn() + Copy + 'static,
    R: Fn() + Copy + 'static,
{
    /// Vertical scroll has no discrete pages to step through, so the arrows are
    /// left to the scroll container there.
    fn bind(self) {
        let Self {
            advance,
            retreat,
            rtl,
            enabled,
        } = self;

        let handle = window_event_listener(ev::keydown, move |event| {
            if !enabled.get_untracked() {
                return;
            }

            let rtl = rtl.get_untracked();

            match event.key().as_str() {
                "ArrowRight" => {
                    event.prevent_default();
                    if rtl { retreat() } else { advance() }
                }
                "ArrowLeft" => {
                    event.prevent_default();
                    if rtl { advance() } else { retreat() }
                }
                " " | "PageDown" => {
                    event.prevent_default();
                    advance();
                }
                "PageUp" => {
                    event.prevent_default();
                    retreat();
                }
                _ => {}
            }
        });

        on_cleanup(move || handle.remove());
    }
}

struct FullscreenKeys<F, E>
where
    F: Fn(bool) + Copy + 'static,
    E: Fn() + Copy + 'static,
{
    is_fullscreen: RwSignal<bool>,
    apply: F,
    exit: E,
    enabled: Signal<bool>,
}

impl<F, E> FullscreenKeys<F, E>
where
    F: Fn(bool) + Copy + 'static,
    E: Fn() + Copy + 'static,
{
    fn bind(self) {
        let Self {
            is_fullscreen,
            apply,
            exit,
            enabled,
        } = self;

        let handle = window_event_listener(ev::keydown, move |event| {
            if !enabled.get_untracked() {
                return;
            }

            // A shortcut must not fire while someone is typing into the
            // settings dialog behind the reader.
            if let Some(target) = event.target() {
                let editing = target.dyn_ref::<HtmlInputElement>().is_some()
                    || target.dyn_ref::<HtmlTextAreaElement>().is_some()
                    || target
                        .dyn_ref::<HtmlElement>()
                        .is_some_and(|element| element.is_content_editable());

                if editing {
                    return;
                }
            }

            match event.key().as_str() {
                "f" | "F" => {
                    event.prevent_default();
                    apply(!is_fullscreen.get_untracked());
                }
                "Escape" => {
                    if is_fullscreen.get_untracked() {
                        apply(false);
                    } else {
                        exit();
                    }
                }
                _ => {}
            }
        });

        on_cleanup(move || handle.remove());
    }
}
