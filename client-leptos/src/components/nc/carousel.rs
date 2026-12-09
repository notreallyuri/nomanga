use crate::icons::nc::chevron::ChevronDown;
use crate::icons::nc::chevron::ChevronLeft;
use crate::icons::nc::chevron::ChevronRight;
use crate::icons::nc::chevron::ChevronUp;
use nocomponents::cn;
use nocomponents::primitives::carousel::CarouselButtonRoot;
use nocomponents::primitives::carousel::CarouselContentRoot;
use nocomponents::primitives::carousel::CarouselItemRoot;
use nocomponents::primitives::carousel::CarouselRoot;
use nocomponents::primitives::carousel::CarouselStep;
use nocomponents::primitives::carousel::use_carousel;
use nocomponents::utils::icon::IconSlot;
use leptos::prelude::*;

#[allow(unused_imports)]
pub use nocomponents::primitives::carousel::CarouselStepSize;
#[allow(unused_imports)]
pub use nocomponents::utils::types::Orientation;

#[component]
pub fn Carousel(
    #[prop(into, default = Orientation::Horizontal.into())] orientation: Signal<Orientation>,
    #[prop(optional, into)] wrap: Signal<bool>,
    #[prop(optional, into)] step: Signal<CarouselStepSize>,
    #[prop(optional, into)] index: RwSignal<usize>,
    #[prop(optional, into)] label: Signal<String>,
    #[prop(optional, into)] class: Signal<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <CarouselRoot
            orientation=orientation
            wrap=wrap
            step=step
            index=index
            label=label
            class=move || cn!("group/carousel relative", class.get())
        >
            {children()}
        </CarouselRoot>
    }
}

#[component]
pub fn CarouselContent(
    #[prop(optional, into)] class: Signal<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <CarouselContentRoot class=move || {
            cn!(
                "flex snap-x snap-mandatory scroll-smooth overflow-auto [-ms-overflow-style:none] [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
                "data-[orientation=vertical]:snap-y data-[orientation=vertical]:flex-col",
                class.get()
            )
        }>{children()}</CarouselContentRoot>
    }
}

#[component]
pub fn CarouselItem(
    #[prop(optional, into)] class: Signal<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <CarouselItemRoot class=move || {
            cn!("min-w-0 shrink-0 grow-0 basis-full snap-start pl-4", class.get())
        }>{children()}</CarouselItemRoot>
    }
}

#[component]
pub fn CarouselPrevious(
    #[prop(optional, into)] class: Signal<String>,
    #[prop(optional, into)] disabled: Signal<bool>,
    #[prop(optional, into)] icon: Option<ViewFn>,
) -> impl IntoView {
    view! { <CarouselButton step=CarouselStep::Previous class=class disabled=disabled icon=icon /> }
}

#[component]
pub fn CarouselNext(
    #[prop(optional, into)] class: Signal<String>,
    #[prop(optional, into)] disabled: Signal<bool>,
    #[prop(optional, into)] icon: Option<ViewFn>,
) -> impl IntoView {
    view! { <CarouselButton step=CarouselStep::Next class=class disabled=disabled icon=icon /> }
}

#[component]
fn CarouselButton(
    step: CarouselStep,
    #[prop(optional, into)] class: Signal<String>,
    #[prop(optional, into)] disabled: Signal<bool>,
    icon: Option<ViewFn>,
) -> impl IntoView {
    let ctx = use_carousel();
    let previous = step == CarouselStep::Previous;

    view! {
        <CarouselButtonRoot
            step=step
            disabled=disabled
            class=move || {
                cn!(
                    "absolute inline-flex size-8 items-center justify-center rounded-full border bg-background text-foreground shadow-xs transition-colors hover:bg-accent hover:text-accent-foreground focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:outline-none disabled:pointer-events-none disabled:opacity-50",
                    if previous {
                        "top-1/2 -left-4 -translate-y-1/2 data-[orientation=vertical]:-top-4 data-[orientation=vertical]:left-1/2 data-[orientation=vertical]:-translate-x-1/2 data-[orientation=vertical]:translate-y-0"
                    } else {
                        "top-1/2 -right-4 -translate-y-1/2 data-[orientation=vertical]:-bottom-4 data-[orientation=vertical]:left-1/2 data-[orientation=vertical]:top-auto data-[orientation=vertical]:right-auto data-[orientation=vertical]:-translate-x-1/2 data-[orientation=vertical]:translate-y-0"
                    },
                    class.get()
                )
            }
        >
            <IconSlot
                icon=icon
                fallback=move || {
                    move || match (previous, ctx.orientation.get()) {
                        (true, Orientation::Horizontal) => view! { <ChevronLeft /> }.into_any(),
                        (false, Orientation::Horizontal) => view! { <ChevronRight /> }.into_any(),
                        (true, Orientation::Vertical) => view! { <ChevronUp /> }.into_any(),
                        (false, Orientation::Vertical) => view! { <ChevronDown /> }.into_any(),
                    }
                }
                data_slot="carousel-icon"
                class="flex size-4 shrink-0 items-center justify-center [&>svg]:size-full"
            />
            <span class="sr-only">{if previous { "Previous slide" } else { "Next slide" }}</span>
        </CarouselButtonRoot>
    }
}
