use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptos::wasm_bindgen::prelude::Closure;
use leptos::web_sys::{
    Element, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit,
};
use nocomponents::cn;
use nocomponents::deps::leptos_node_ref::AnyNodeRef;
use nomanga_core::data::chapter::Page;
use nomanga_dto::settings::reader::ZoomBehavior;
use phosphor_leptos::{ARROW_CLOCKWISE, IMAGE_BROKEN, Icon};
use std::time::Duration;

use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::reader::page_scrubber::PageScrubber;

const EAGER_PAGES: usize = 3;
const BOTTOM_SLACK: i32 = 48;
const RETRY_MS: u64 = 1200;

#[component]
pub fn StripReader(
    #[prop(into)] pages: Signal<Vec<Page>>,
    #[prop(into)] zoom: Signal<ZoomBehavior>,
    #[prop(into)] zoom_level: Signal<Option<f32>>,
    #[prop(default = Signal::stored(0), into)] initial_index: Signal<usize>,
    on_index_change: Callback<usize>,
    on_toggle_chrome: Callback<()>,
) -> impl IntoView {
    let container = AnyNodeRef::new();
    let current = RwSignal::new(initial_index.get_untracked());

    let report = move |index: usize| {
        current.set(index);
        on_index_change.run(index);
    };

    // Pages are addressed by their `data-page-index` attribute rather than by a
    // held collection of refs: the strip is a `For`, so the elements come and go
    // with the list and a stored ref would outlive the node it names.
    let page_element = move |index: usize| -> Option<Element> {
        container
            .get_untracked()?
            .query_selector(&format!("[data-page-index=\"{index}\"]"))
            .ok()
            .flatten()
    };

    let seek = Callback::new(move |index: usize| {
        if let Some(element) = page_element(index) {
            element.scroll_into_view_with_bool(true);
        }
    });

    // The resume position is applied once, and only after the page it names has
    // been laid out -- scrolling to an element that is not there yet is a no-op
    // that would silently drop the restore.
    let restored = StoredValue::new(false);
    Effect::new(move |_| {
        pages.track();

        if restored.get_value() {
            return;
        }

        let index = initial_index.get();
        if index == 0 {
            restored.set_value(true);
            return;
        }

        if let Some(element) = page_element(index) {
            element.scroll_into_view_with_bool(true);
            restored.set_value(true);
        }
    });

    // Whichever page covers the middle third of the viewport is the one being
    // read, which is what the observer's negative margins express.
    Effect::new(move |_| {
        pages.track();

        let Some(root) = container.get_untracked() else {
            return;
        };

        let callback = Closure::<dyn FnMut(js_sys::Array)>::new(move |entries: js_sys::Array| {
            let mut best: Option<(f64, usize)> = None;

            for entry in entries.iter() {
                let Ok(entry) = entry.dyn_into::<IntersectionObserverEntry>() else {
                    continue;
                };

                if !entry.is_intersecting() {
                    continue;
                }

                let ratio = entry.intersection_ratio();
                let index = entry
                    .target()
                    .get_attribute("data-page-index")
                    .and_then(|value| value.parse::<usize>().ok())
                    .unwrap_or(0);

                if best.is_none_or(|(top, _)| ratio > top) {
                    best = Some((ratio, index));
                }
            }

            if let Some((_, index)) = best {
                report(index);
            }
        });

        let options = IntersectionObserverInit::new();
        options.set_root(Some(&root));
        options.set_root_margin("-33% 0px -33% 0px");
        options.set_threshold(&js_sys::Array::of3(&0.0.into(), &0.5.into(), &1.0.into()));

        let Ok(observer) =
            IntersectionObserver::new_with_options(callback.as_ref().unchecked_ref(), &options)
        else {
            return;
        };

        for index in 0..pages.get_untracked().len() {
            if let Some(element) = page_element(index) {
                observer.observe(&element);
            }
        }

        let live = StoredValue::new_local(Some((observer, callback)));

        on_cleanup(move || {
            live.update_value(|slot| {
                if let Some((observer, callback)) = slot.take() {
                    observer.disconnect();
                    drop(callback);
                }
            });
        });
    });

    // The last page is often too short to ever win the middle third, so hitting
    // the bottom is taken as reaching it -- which is what marks a chapter read.
    let check_bottom = move || {
        // Runs a frame after the scroll, by when the reader may be unmounted.
        let Some(element) = container.try_get_untracked().flatten() else {
            return;
        };

        let Some(total) = pages.try_with_untracked(Vec::len) else {
            return;
        };
        if total == 0 {
            return;
        }

        let at_bottom = element.scroll_top() + element.client_height()
            >= element.scroll_height() - BOTTOM_SLACK;

        if at_bottom {
            report(total - 1);
        }
    };

    // Scroll events outrun the frames that show them, and each of those three
    // reads forces the layout the browser was about to do anyway. Coalescing to
    // one measurement per frame is what keeps a long chapter from stuttering
    // under the finger.
    let pending = StoredValue::new_local(None::<AnimationFrameRequestHandle>);
    let on_scroll = move |_| {
        if pending.with_value(Option::is_some) {
            return;
        }

        let handle = request_animation_frame_with_handle(move || {
            pending.try_set_value(None);
            check_bottom();
        });

        if let Ok(handle) = handle {
            pending.set_value(Some(handle));
        }
    };

    on_cleanup(move || {
        if let Some(Some(handle)) = pending.try_get_value() {
            handle.cancel();
        }
    });

    view! {
        <div class="relative h-full w-full">
            <div
                node_ref=container
                on:scroll=on_scroll
                class="h-full w-full overflow-y-auto overscroll-contain [scrollbar-width:none] [&::-webkit-scrollbar]:hidden"
            >
                <div
                    class=move || {
                        cn!(
                            "mx-auto flex flex-col",
                            if zoom.get() == ZoomBehavior::ActualSize {
                                "w-max"
                            } else {
                                "w-full max-w-3xl"
                            },
                        )
                    }
                    style=move || {
                        match (zoom.get(), zoom_level.get()) {
                            (ZoomBehavior::Manual, Some(level)) => {
                                format!("width: {}%; max-width: none;", level * 100.0)
                            }
                            _ => String::new(),
                        }
                    }
                >
                    {move || {
                        pages
                            .get()
                            .into_iter()
                            .enumerate()
                            .map(|(index, page)| {
                                view! {
                                    <StripPage
                                        url=page.image_url
                                        index=index
                                        eager=index < EAGER_PAGES
                                        on_toggle_chrome=on_toggle_chrome
                                    />
                                }
                            })
                            .collect_view()
                    }}
                </div>
            </div>

            <PageScrubber
                current=current
                total=Signal::derive(move || pages.get().len())
                on_seek=seek
            />
        </div>
    }
}

#[derive(Clone, Copy, PartialEq)]
enum LoadState {
    Loading,
    Loaded,
    Error,
}

#[component]
fn StripPage(
    url: String,
    index: usize,
    eager: bool,
    on_toggle_chrome: Callback<()>,
) -> impl IntoView {
    let state = RwSignal::new(LoadState::Loading);
    let attempt = RwSignal::new(0u32);
    let auto_retried = StoredValue::new(false);
    let base = StoredValue::new(url);

    // A retry has to change the URL or the browser serves the same failure back
    // out of its cache, so each attempt carries a throwaway parameter.
    let src = Signal::derive(move || {
        let url = base.get_value();
        let attempt = attempt.get();

        if attempt == 0 {
            return url;
        }

        let separator = if url.contains('?') { '&' } else { '?' };
        format!("{url}{separator}_r={attempt}")
    });

    let retry = move || {
        state.set(LoadState::Loading);
        attempt.update(|value| *value += 1);
    };

    // One silent retry: a page that fails once is usually a hiccup, and a
    // viewer scrolling through a chapter should not have to press anything.
    Effect::new(move |_| {
        if state.get() != LoadState::Error || auto_retried.get_value() {
            return;
        }

        auto_retried.set_value(true);
        set_timeout(retry, Duration::from_millis(RETRY_MS));
    });

    view! {
        <div
            data-page-index=index.to_string()
            on:click=move |_| on_toggle_chrome.run(())
            class=move || {
                cn!(if state.get() == LoadState::Loaded { "" } else { "min-h-[60vh]" })
            }
        >
            <Show when=move || state.get() != LoadState::Error>
                {move || {
                    view! {
                        <img
                            src=src.get()
                            alt=""
                            draggable="false"
                            decoding="async"
                            loading=if eager { "eager" } else { "lazy" }
                            class=move || {
                                cn!(
                                    "block w-full select-none transition-opacity",
                                    if state.get() == LoadState::Loading {
                                        "opacity-0"
                                    } else {
                                        "opacity-100"
                                    },
                                )
                            }
                            on:load=move |_| state.set(LoadState::Loaded)
                            on:error=move |_| state.set(LoadState::Error)
                        />
                    }
                }}
            </Show>

            <Show when=move || state.get() == LoadState::Loading>
                <div class="flex h-[60vh] items-center justify-center">
                    <div class="text-sm text-white/40 tabular-nums">{index + 1}</div>
                </div>
            </Show>

            <Show when=move || state.get() == LoadState::Error>
                <div class="flex h-[60vh] flex-col items-center justify-center gap-3 border border-white/10 border-dashed">
                    <span class="text-white/40">
                        <Icon icon=IMAGE_BROKEN size="32px" />
                    </span>
                    <p class="text-sm text-white/60">
                        {format!("Page {} failed to load", index + 1)}
                    </p>
                    <Button
                        size=ButtonSize::Sm
                        variant=ButtonVariant::Secondary
                        on_click=Callback::new(move |event: leptos::ev::MouseEvent| {
                            event.stop_propagation();
                            retry();
                        })
                    >
                        <Icon icon=ARROW_CLOCKWISE />
                        "Retry"
                    </Button>
                </div>
            </Show>
        </div>
    }
}
