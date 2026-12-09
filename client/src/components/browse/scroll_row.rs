use leptos::prelude::*;
use nocomponents::cn;
use nocomponents::primitives::carousel::{
    CarouselButtonRoot, CarouselContentRoot, CarouselItemRoot, CarouselRoot, CarouselStep,
    CarouselStepSize, use_carousel,
};
use nocomponents::utils::types::Orientation;
use phosphor_leptos::{CARET_LEFT, CARET_RIGHT, Icon};

const ARROW_CLASS: &str = "absolute top-1/2 z-20 hidden size-9 -translate-y-1/2 items-center justify-center rounded-full border border-border bg-background/90 text-foreground shadow-md backdrop-blur transition-opacity duration-200 hover:bg-background md:flex";

/// A horizontally scrolling strip with edge fades and hover arrows backed by
/// `nocomponents` `Carousel` in viewport-fraction stepping mode.
#[component]
pub fn ScrollRow(
    #[prop(optional, into)] content_class: Signal<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <CarouselRoot
            orientation=Orientation::Horizontal
            step=CarouselStepSize::Fraction(0.85)
            class="group/row relative isolate min-w-0"
        >
            <ScrollRowControls />

            <CarouselContentRoot class=move || {
                cn!(
                    "grid snap-x snap-proximity grid-flow-col overflow-x-auto overscroll-x-contain scroll-smooth pb-2 [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
                    content_class.get(),
                )
            }>
                {children()}
            </CarouselContentRoot>
        </CarouselRoot>
    }
}

#[component]
pub fn ScrollRowItem(
    #[prop(optional, into)] class: Signal<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <CarouselItemRoot class=move || cn!("shrink-0 snap-start", class.get())>
            {children()}
        </CarouselItemRoot>
    }
}

#[component]
fn ScrollRowControls() -> impl IntoView {
    let carousel = use_carousel();
    let has_prev = Signal::derive(move || !carousel.at_start.get());
    let has_next = Signal::derive(move || !carousel.at_end.get());

    view! {
        <EdgeFade side=Side::Left shown=has_prev />
        <EdgeFade side=Side::Right shown=has_next />

        <CarouselButtonRoot
            step=CarouselStep::Previous
            class=move || {
                cn!(
                    ARROW_CLASS,
                    "left-1",
                    if has_prev.get() {
                        "opacity-0 group-hover/row:opacity-100"
                    } else {
                        "pointer-events-none opacity-0"
                    },
                )
            }
        >
            <Icon icon=CARET_LEFT />
            <span class="sr-only">"Previous"</span>
        </CarouselButtonRoot>

        <CarouselButtonRoot
            step=CarouselStep::Next
            class=move || {
                cn!(
                    ARROW_CLASS,
                    "right-1",
                    if has_next.get() {
                        "opacity-0 group-hover/row:opacity-100"
                    } else {
                        "pointer-events-none opacity-0"
                    },
                )
            }
        >
            <Icon icon=CARET_RIGHT />
            <span class="sr-only">"Next"</span>
        </CarouselButtonRoot>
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
