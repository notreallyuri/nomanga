use leptos::prelude::*;
use nocomponents::cn;
use nocomponents::primitives::slider::{
    SliderRangeRoot, SliderRoot, SliderThumbRoot, SliderTrackRoot, use_slider,
};
use nocomponents::utils::types::Orientation;
use std::time::Duration;

const TICK_LIMIT: usize = 40;
const IDLE_MS: u64 = 1600;

#[component]
fn DragSync(dragging: RwSignal<bool>) -> impl IntoView {
    let slider = use_slider();

    Effect::new(move |_| {
        let active = slider.active_thumb.get().is_some();
        if dragging.get_untracked() != active {
            dragging.set(active);
        }
    });
}

/// A vertical seek rail that fades itself out when nothing is happening. It
/// wakes on the page changing under it as well as on pointer movement, so
/// paging with the keyboard still shows where you are.
#[component]
pub fn PageScrubber(
    #[prop(into)] current: Signal<usize>,
    #[prop(into)] total: Signal<usize>,
    on_seek: Callback<usize>,
    #[prop(optional, into)] pinned: Signal<bool>,
) -> impl IntoView {
    let dragging = RwSignal::new(false);
    let visible = RwSignal::new(false);
    let idle = StoredValue::new(None::<TimeoutHandle>);

    let wake = move || {
        visible.set(true);

        idle.update_value(|handle| {
            if let Some(handle) = handle.take() {
                handle.clear();
            }

            *handle =
                set_timeout_with_handle(move || visible.set(false), Duration::from_millis(IDLE_MS))
                    .ok();
        });
    };

    let slider_value = RwSignal::new(vec![(current.get_untracked() + 1).max(1) as f64]);

    Effect::new(move |_| {
        let page = (current.get() + 1).max(1) as f64;
        current.track();
        wake();

        if slider_value.with_untracked(|v| v.first().copied().unwrap_or(1.0) != page) {
            slider_value.set(vec![page]);
        }
    });

    on_cleanup(move || {
        idle.update_value(|handle| {
            if let Some(handle) = handle.take() {
                handle.clear();
            }
        });
    });

    let on_value_change = Callback::new(move |values: Vec<f64>| {
        wake();
        let page = (values.first().copied().unwrap_or(1.0).round() as usize).max(1);
        let max_index = total.get_untracked().saturating_sub(1);
        let next = (page - 1).min(max_index);
        if next != current.get_untracked() {
            on_seek.run(next);
        }
    });

    view! {
        <Show when=move || { total.get() > 1 }>
            <div
                class="absolute inset-y-20 right-0 z-10 flex w-16 items-center justify-end pr-2"
                on:pointerenter=move |_| wake()
                on:pointermove=move |_| wake()
            >
                <div class=move || {
                    cn!(
                        "flex h-[70%] flex-col items-center gap-2 transition-opacity duration-200",
                        if visible.get() || dragging.get() || pinned.get() {
                            "opacity-100"
                        } else {
                            "opacity-0"
                        },
                    )
                }>
                    <div class="rounded bg-black/70 px-1.5 py-0.5 font-medium text-white text-xs tabular-nums">
                        {move || current.get() + 1}
                    </div>

                    <SliderRoot
                        min=1.0
                        max=Signal::derive(move || total.get().max(1) as f64)
                        step=1.0
                        orientation=Orientation::Vertical
                        inverted=true
                        value=slider_value
                        on_value_change=on_value_change
                        class="relative flex w-4 flex-1 cursor-pointer touch-none flex-col items-center select-none"
                    >
                        <DragSync dragging=dragging />

                        <SliderTrackRoot class="relative w-1.5 flex-1 overflow-visible rounded-full bg-white/20">
                            <SliderRangeRoot class="absolute inset-x-0 rounded-full bg-white/70" />

                            {move || {
                                let total = total.get();
                                if total > TICK_LIMIT {
                                    return ().into_any();
                                }

                                (0..total)
                                    .map(|tick| {
                                        let offset = tick as f64 / (total - 1) as f64 * 100.0;
                                        view! {
                                            <div
                                                class="pointer-events-none absolute left-1/2 h-px w-3 -translate-x-1/2 bg-black/40"
                                                style=format!("top: {offset}%")
                                            />
                                        }
                                    })
                                    .collect_view()
                                    .into_any()
                            }}
                        </SliderTrackRoot>

                        <SliderThumbRoot
                            aria_label="Page"
                            class=move || {
                                cn!(
                                    "absolute left-1/2 block -translate-x-1/2 rounded-full bg-white shadow outline-none transition-transform focus-visible:ring-2 focus-visible:ring-white/80",
                                    if dragging.get() { "size-4" } else { "size-3" },
                                )
                            }
                        />
                    </SliderRoot>

                    <div class="rounded bg-black/70 px-1.5 py-0.5 text-white/70 text-xs tabular-nums">
                        {move || total.get()}
                    </div>
                </div>
            </div>
        </Show>
    }
}
