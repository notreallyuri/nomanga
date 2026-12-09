use leptos::prelude::*;
use leptos::web_sys::HtmlImageElement;
use nocomponents::cn;
use nocomponents::deps::leptos_node_ref::AnyNodeRef;
use nomanga_core::data::chapter::Page;
use nomanga_dto::settings::reader::ZoomBehavior;

use crate::components::reader::page_scrubber::PageScrubber;
use crate::components::reader::paging::spread_start;

const PRELOAD: usize = 3;

fn zoom_class(zoom: ZoomBehavior) -> &'static str {
    match zoom {
        ZoomBehavior::FitWidth => "w-full h-auto",
        ZoomBehavior::FitHeight => {
            "h-[calc(100svh-var(--titlebar-h))] w-auto max-w-none object-contain"
        }
        ZoomBehavior::ActualSize => "max-w-none",
        ZoomBehavior::Manual => "h-auto",
    }
}

#[component]
pub fn PagedReader(
    #[prop(into)] pages: Signal<Vec<Page>>,
    #[prop(into)] index: Signal<usize>,
    #[prop(into)] double: Signal<bool>,
    #[prop(into)] rtl: Signal<bool>,
    #[prop(into)] zoom: Signal<ZoomBehavior>,
    #[prop(into)] zoom_level: Signal<Option<f32>>,
    on_advance: Callback<()>,
    on_retreat: Callback<()>,
    on_toggle_chrome: Callback<()>,
    on_seek: Callback<usize>,
) -> impl IntoView {
    let scroll = AnyNodeRef::new();

    let spread = Signal::derive(move || {
        let pages = pages.get();
        let index = index.get();

        if !double.get() || index == 0 {
            return pages.get(index).cloned().into_iter().collect::<Vec<_>>();
        }

        let start = spread_start(index);

        [pages.get(start), pages.get(start + 1)]
            .into_iter()
            .flatten()
            .cloned()
            .collect()
    });

    let ordered = Signal::derive(move || {
        let mut spread = spread.get();
        if rtl.get() {
            spread.reverse();
        }
        spread
    });

    // The next few pages are fetched into the browser's image cache so paging
    // forward does not wait on the network each time.
    Effect::new(move |_| {
        let pages = pages.get();
        let index = index.get();

        for page in pages.iter().skip(index + 1).take(PRELOAD) {
            if let Ok(image) = HtmlImageElement::new() {
                image.set_src(&page.image_url);
            }
        }
    });

    Effect::new(move |_| {
        index.track();
        if let Some(element) = scroll.get_untracked() {
            element.set_scroll_top(0);
            element.set_scroll_left(0);
        }
    });

    view! {
        <div class="relative h-full w-full">
            <div node_ref=scroll class="h-full w-full overflow-auto">
                <div class="relative flex min-h-full w-full">
                    <div class=move || {
                        cn!(
                            "m-auto flex items-start justify-center gap-0.5",
                            if zoom.get() == ZoomBehavior::FitWidth { "w-full" } else { "" },
                        )
                    }>
                        <For
                            each=move || ordered.get()
                            key=|page| page.image_url.clone()
                            children=move |page| {
                                view! {
                                    <img
                                        src=page.image_url.clone()
                                        alt=""
                                        decoding="async"
                                        draggable="false"
                                        class=move || cn!("select-none", zoom_class(zoom.get()))
                                        style=move || {
                                            match (zoom.get(), zoom_level.get()) {
                                                (ZoomBehavior::Manual, Some(level)) => {
                                                    format!(
                                                        "width: {}%; max-width: none;",
                                                        level * 100.0,
                                                    )
                                                }
                                                _ => String::new(),
                                            }
                                        }
                                    />
                                }
                            }
                        />
                    </div>

                    // Three tap zones over the page: back, chrome, forward.
                    // Sticky so they stay reachable when a zoomed page scrolls.
                    <div class="pointer-events-none absolute inset-0">
                        <div class="sticky top-0 flex h-[calc(100svh-var(--titlebar-h))]">
                            <button
                                type="button"
                                tabindex="-1"
                                aria-label=move || {
                                    if rtl.get() { "Next page" } else { "Previous page" }
                                }
                                class="pointer-events-auto h-full w-1/3 cursor-w-resize outline-none focus-visible:outline-none"
                                on:click=move |_| {
                                    if rtl.get_untracked() {
                                        on_advance.run(());
                                    } else {
                                        on_retreat.run(());
                                    }
                                }
                            />
                            <button
                                type="button"
                                tabindex="-1"
                                aria-label="Toggle controls"
                                class="pointer-events-auto h-full w-1/3 outline-none focus-visible:outline-none"
                                on:click=move |_| on_toggle_chrome.run(())
                            />
                            <button
                                type="button"
                                tabindex="-1"
                                aria-label=move || {
                                    if rtl.get() { "Previous page" } else { "Next page" }
                                }
                                class="pointer-events-auto h-full w-1/3 cursor-e-resize outline-none focus-visible:outline-none"
                                on:click=move |_| {
                                    if rtl.get_untracked() {
                                        on_retreat.run(());
                                    } else {
                                        on_advance.run(());
                                    }
                                }
                            />
                        </div>
                    </div>
                </div>
            </div>

            <PageScrubber
                current=index
                total=Signal::derive(move || pages.get().len())
                on_seek=on_seek
            />
        </div>
    }
}
