use leptos::prelude::*;
use nocomponents::cn;
use nocomponents::deps::leptos_node_ref::AnyNodeRef;
use phosphor_leptos::{CARET_LEFT, CARET_RIGHT, Icon};

/// A horizontally scrolling strip with edge fades and hover arrows. The edges
/// are measured rather than inferred from item count: the same row holds cards
/// of one width at several viewport widths.
#[component]
pub fn ScrollRow(
    #[prop(optional, into)] content_class: Signal<String>,
    children: Children,
) -> impl IntoView {
    let node = AnyNodeRef::new();
    let at_start = RwSignal::new(false);
    let at_end = RwSignal::new(false);

    // Also runs a frame late, when the row may already be unmounted.
    let measure = move || {
        let Some(element) = node.try_get_untracked().flatten() else {
            return;
        };

        let left = element.scroll_left() as f64;
        let width = element.client_width() as f64;
        let total = element.scroll_width() as f64;

        at_start.try_set(left > 4.0);
        at_end.try_set(left + width < total - 4.0);
    };

    Effect::new(move |_| {
        node.track();
        measure();
    });

    // The strip carries `scroll-smooth`, so moving `scrollLeft` animates --
    // no need for the scroll-options API, which this web-sys build omits.
    let page = move |direction: f64| {
        let Some(element) = node.get_untracked() else {
            return;
        };

        let step = element.client_width() as f64 * 0.85 * direction;
        element.set_scroll_left(element.scroll_left() + step as i32);
    };

    // Same bargain as the reader's strip: the edge measurement is three layout
    // reads, and a horizontal flick fires far more scroll events than there are
    // frames to draw them in.
    let pending = StoredValue::new_local(None::<AnimationFrameRequestHandle>);
    let on_scroll = move |_| {
        if pending.with_value(Option::is_some) {
            return;
        }

        let handle = request_animation_frame_with_handle(move || {
            pending.try_set_value(None);
            measure();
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
        <div class="group/row relative isolate min-w-0">
            <EdgeFade side=Side::Left shown=at_start />
            <EdgeFade side=Side::Right shown=at_end />
            <ScrollArrow
                side=Side::Left
                shown=at_start
                on_click=Callback::new(move |_| page(-1.0))
            />
            <ScrollArrow
                side=Side::Right
                shown=at_end
                on_click=Callback::new(move |_| page(1.0))
            />

            <div
                node_ref=node
                on:scroll=on_scroll
                class=move || {
                    cn!(
                        "grid snap-x snap-proximity grid-flow-col overflow-x-auto overscroll-x-contain scroll-smooth pb-2 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
                        content_class.get(),
                    )
                }
            >
                {children()}
            </div>
        </div>
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Left,
    Right,
}

#[component]
fn EdgeFade(side: Side, #[prop(into)] shown: Signal<bool>) -> impl IntoView {
    let placement = match side {
        Side::Left => "left-0 bg-linear-to-r from-background to-transparent",
        Side::Right => "right-0 bg-linear-to-l from-background to-transparent",
    };

    view! {
        <div
            aria-hidden="true"
            class=move || {
                cn!(
                    "pointer-events-none absolute inset-y-0 z-10 w-10 pb-2 transition-opacity duration-200",
                    placement,
                    if shown.get() { "opacity-100" } else { "opacity-0" },
                )
            }
        />
    }
}

#[component]
fn ScrollArrow(
    side: Side,
    #[prop(into)] shown: Signal<bool>,
    on_click: Callback<()>,
) -> impl IntoView {
    let placement = match side {
        Side::Left => "left-1",
        Side::Right => "right-1",
    };

    view! {
        <button
            type="button"
            aria-hidden="true"
            tabindex="-1"
            on:click=move |_| on_click.run(())
            class=move || {
                cn!(
                    "absolute top-1/2 z-20 hidden size-9 -translate-y-1/2 items-center justify-center rounded-full border border-border bg-background/90 text-foreground shadow-md backdrop-blur transition-opacity duration-200 hover:bg-background md:flex",
                    placement,
                    if shown.get() {
                        "opacity-0 group-hover/row:opacity-100"
                    } else {
                        "pointer-events-none opacity-0"
                    },
                )
            }
        >
            {match side {
                Side::Left => view! { <Icon icon=CARET_LEFT /> },
                Side::Right => view! { <Icon icon=CARET_RIGHT /> },
            }}
        </button>
    }
}
