use nocomponents::cn;
use nocomponents::primitives::scroll_area::ScrollAreaRoot;
use nocomponents::primitives::scroll_area::ScrollAreaScrollbarRoot;
use nocomponents::primitives::scroll_area::ScrollAreaThumbRoot;
use nocomponents::primitives::scroll_area::ScrollAreaViewportRoot;
use leptos::prelude::*;

#[allow(unused_imports)]
pub use nocomponents::utils::types::Orientation;

#[component]
pub fn ScrollArea(
    #[prop(optional, into)] class: Signal<String>,
    #[prop(optional, into)] horizontal: Signal<bool>,
    children: Children,
) -> impl IntoView {
    view! {
        <ScrollAreaRoot class=move || {
            cn!("group/scroll-area relative overflow-hidden", class.get())
        }>
            <ScrollAreaViewport>{children()}</ScrollAreaViewport>
            <ScrollAreaScrollbar orientation=Orientation::Vertical>
                <ScrollAreaThumb orientation=Orientation::Vertical />
            </ScrollAreaScrollbar>
            {move || {
                horizontal
                    .get()
                    .then(|| {
                        view! {
                            <ScrollAreaScrollbar orientation=Orientation::Horizontal>
                                <ScrollAreaThumb orientation=Orientation::Horizontal />
                            </ScrollAreaScrollbar>
                        }
                    })
            }}
        </ScrollAreaRoot>
    }
}

#[component]
pub fn ScrollAreaViewport(
    #[prop(optional, into)] class: Signal<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <ScrollAreaViewportRoot class=move || {
            cn!(
                "h-full w-full rounded-[inherit] outline-none focus-visible:ring-3 focus-visible:ring-ring/50 [&::-webkit-scrollbar]:hidden",
                class.get()
            )
        }>{children()}</ScrollAreaViewportRoot>
    }
}

#[component]
pub fn ScrollAreaScrollbar(
    #[prop(default = Orientation::Vertical)] orientation: Orientation,
    #[prop(optional, into)] class: Signal<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <ScrollAreaScrollbarRoot
            orientation=orientation
            class=move || {
                cn!(
                    "absolute flex touch-none p-0.5 opacity-0 transition-opacity select-none data-[state=hidden]:pointer-events-none",
                    "group-hover/scroll-area:opacity-100 hover:opacity-100 data-[state=visible]:opacity-60",
                    "data-[orientation=vertical]:top-0 data-[orientation=vertical]:right-0 data-[orientation=vertical]:h-full data-[orientation=vertical]:w-2.5",
                    "data-[orientation=horizontal]:bottom-0 data-[orientation=horizontal]:left-0 data-[orientation=horizontal]:h-2.5 data-[orientation=horizontal]:w-full data-[orientation=horizontal]:flex-col",
                    class.get()
                )
            }
        >
            {children()}
        </ScrollAreaScrollbarRoot>
    }
}

#[component]
pub fn ScrollAreaThumb(
    #[prop(default = Orientation::Vertical)] orientation: Orientation,
    #[prop(optional, into)] class: Signal<String>,
) -> impl IntoView {
    view! {
        <ScrollAreaThumbRoot
            orientation=orientation
            class=move || {
                cn!(
                    "relative rounded-full bg-border transition-colors hover:bg-muted-foreground/60 data-[state=dragging]:bg-muted-foreground/80",
                    "data-[orientation=vertical]:w-full data-[orientation=horizontal]:h-full",
                    class.get()
                )
            }
        />
    }
}
