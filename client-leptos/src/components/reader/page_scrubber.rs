use leptos::ev;
use leptos::prelude::*;
use nocomponents::cn;
use nocomponents::deps::leptos_node_ref::AnyNodeRef;
use std::time::Duration;

const TICK_LIMIT: usize = 40;
const IDLE_MS: u64 = 1600;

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
    let track = AnyNodeRef::new();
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

    Effect::new(move |_| {
        current.track();
        wake();
    });

    on_cleanup(move || {
        idle.update_value(|handle| {
            if let Some(handle) = handle.take() {
                handle.clear();
            }
        });
    });

    let index_at = move |client_y: f64| -> usize {
        let total = total.get_untracked();
        let Some(element) = track.get_untracked() else {
            return 0;
        };

        if total == 0 {
            return 0;
        }

        let rect = element.get_bounding_client_rect();
        if rect.height() <= 0.0 {
            return 0;
        }

        let ratio = ((client_y - rect.top()) / rect.height()).clamp(0.0, 1.0);

        (ratio * (total - 1) as f64).round() as usize
    };

    // The pointer leaves the rail while dragging, so the move and release are
    // tracked on the window rather than on the track itself.
    Effect::new(move |_| {
        if !dragging.get() {
            return;
        }

        let move_handle = window_event_listener(ev::pointermove, move |event| {
            wake();
            on_seek.run(index_at(event.client_y() as f64));
        });

        let up_handle = window_event_listener(ev::pointerup, move |_| dragging.set(false));

        on_cleanup(move || {
            move_handle.remove();
            up_handle.remove();
        });
    });

    let progress = Signal::derive(move || {
        let total = total.get();
        if total > 1 {
            current.get() as f64 / (total - 1) as f64
        } else {
            0.0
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

                    <div
                        node_ref=track
                        role="slider"
                        tabindex="0"
                        aria-label="Page"
                        aria-valuemin="1"
                        aria-valuemax=move || total.get().to_string()
                        aria-valuenow=move || (current.get() + 1).to_string()
                        class="relative w-1.5 flex-1 cursor-pointer rounded-full bg-white/20"
                        on:keydown=move |event| {
                            match event.key().as_str() {
                                "ArrowUp" => on_seek.run(current.get_untracked().saturating_sub(1)),
                                "ArrowDown" => {
                                    let last = total.get_untracked().saturating_sub(1);
                                    on_seek.run((current.get_untracked() + 1).min(last));
                                }
                                _ => {}
                            }
                        }
                        on:pointerdown=move |event| {
                            dragging.set(true);
                            on_seek.run(index_at(event.client_y() as f64));
                        }
                    >
                        <div
                            class="absolute inset-x-0 top-0 rounded-full bg-white/70"
                            style=move || format!("height: {}%", progress.get() * 100.0)
                        />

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
                                            class="absolute left-1/2 h-px w-3 -translate-x-1/2 bg-black/40"
                                            style=format!("top: {offset}%")
                                        />
                                    }
                                })
                                .collect_view()
                                .into_any()
                        }}

                        <div
                            class=move || {
                                cn!(
                                    "absolute left-1/2 -translate-x-1/2 -translate-y-1/2 rounded-full bg-white shadow transition-transform",
                                    if dragging.get() { "size-4" } else { "size-3" },
                                )
                            }
                            style=move || format!("top: {}%", progress.get() * 100.0)
                        />
                    </div>

                    <div class="rounded bg-black/70 px-1.5 py-0.5 text-white/70 text-xs tabular-nums">
                        {move || total.get()}
                    </div>
                </div>
            </div>
        </Show>
    }
}
