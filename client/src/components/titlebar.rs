use leptos::prelude::*;
use leptos::task::spawn_local;
use nocomponents::cn;
use nocomponents::utils::types::{Align, Side};
use nomanga_dto::window::{WindowButton, WindowControlsLayout};
use phosphor_leptos::{COPY_SIMPLE, Icon, MINUS, SQUARE, X};

use crate::components::brand::BrandMark;
use crate::components::nc::sidebar::SidebarTrigger;
use crate::components::nc::tooltip::{Tooltip, TooltipContent, TooltipTrigger};
use crate::services::window::{
    close_window, fullscreen, is_mac, maximized, minimize_window, on_resized,
    toggle_maximize_window, window_controls,
};

fn modifier_key() -> &'static str {
    let is_mac = leptos::web_sys::window()
        .and_then(|w| w.navigator().user_agent().ok())
        .is_some_and(|ua| ua.contains("Mac"));

    if is_mac { "⌘" } else { "Ctrl+" }
}

#[component]
pub fn Titlebar(
    #[prop(optional)] with_sidebar_toggle: bool,
    #[prop(optional)] auto_hide: bool,
) -> impl IntoView {
    let controls = RwSignal::new(WindowControlsLayout {
        native_left_inset: is_mac(),
        ..Default::default()
    });
    let is_maximized = RwSignal::new(false);
    let is_fullscreen = RwSignal::new(false);

    spawn_local(async move {
        let layout = window_controls().await;
        let needs_max = !layout.left.is_empty() || !layout.right.is_empty();
        controls.set(layout);
        is_fullscreen.set(fullscreen().await);
        if needs_max {
            is_maximized.set(maximized().await);
        }
    });

    on_resized(move || {
        spawn_local(async move {
            is_fullscreen.set(fullscreen().await);
            let layout = controls.get_untracked();
            if !layout.left.is_empty() || !layout.right.is_empty() {
                is_maximized.set(maximized().await);
            }
        });
    });

    // The bar is out of the layout in fullscreen, so anything sized against
    // `--titlebar-h` has to collapse with it.
    Effect::new(move |_| {
        let _ = document().document_element().map(|root| {
            root.toggle_attribute_with_force("data-titlebar-hidden", is_fullscreen.get())
        });
    });

    Effect::new(move |_| {
        let layout = controls.get();
        let collapsible = auto_hide
            && !layout.native_left_inset
            && layout.left.is_empty()
            && layout.right.is_empty();
        let _ = document()
            .document_element()
            .map(|root| root.toggle_attribute_with_force("data-titlebar-autohide", collapsible));
    });

    on_cleanup(|| {
        if let Some(root) = document().document_element() {
            let _ = root.remove_attribute("data-titlebar-autohide");
        }
    });

    let brand_pad = move || {
        let layout = controls.get();
        if layout.native_left_inset {
            "pl-20"
        } else if layout.left.is_empty() {
            "pl-3"
        } else {
            "pl-2"
        }
    };

    view! {
        <Show when=move || !is_fullscreen.get()>
            <div
                data-tauri-drag-region=""
                data-titlebar=""
                class="flex h-(--titlebar-h) shrink-0 select-none items-center overflow-hidden bg-sidebar text-sidebar-foreground/80"
            >
                <Show when=move || !controls.get().left.is_empty()>
                    <div class="flex h-full shrink-0">
                        <For
                            each=move || controls.get().left
                            key=|btn| *btn
                            children=move |btn| render_window_button(btn, is_maximized)
                        />
                    </div>
                </Show>

                <div
                    data-tauri-drag-region=""
                    class=move || cn!("flex items-center gap-2", brand_pad())
                >
                    <span
                        data-tauri-drag-region=""
                        class="pointer-events-none flex items-center gap-2 font-heading font-semibold text-sidebar-foreground text-sm tracking-tight"
                    >
                        <BrandMark class="size-4.5 shrink-0" />
                        "nomanga"
                    </span>

                    {with_sidebar_toggle.then(|| {
                        view! {
                            <Tooltip>
                                <TooltipTrigger>
                                    <SidebarTrigger class="text-sidebar-foreground/70 hover:text-sidebar-foreground" />
                                </TooltipTrigger>
                                <TooltipContent align=Align::Center side=Side::Bottom>
                                    {format!("Toggle sidebar ({}B)", modifier_key())}
                                </TooltipContent>
                            </Tooltip>
                        }
                    })}
                </div>

                <div data-tauri-drag-region="" class="h-full flex-1" />

                <Show when=move || !controls.get().right.is_empty()>
                    <div class="flex h-full shrink-0">
                        <For
                            each=move || controls.get().right
                            key=|btn| *btn
                            children=move |btn| render_window_button(btn, is_maximized)
                        />
                    </div>
                </Show>
            </div>
        </Show>
    }
}

fn render_window_button(button: WindowButton, is_maximized: RwSignal<bool>) -> impl IntoView {
    match button {
        WindowButton::Minimize => view! {
            <ControlButton
                label="Minimize"
                on_click=Callback::new(move |_| {
                    spawn_local(minimize_window());
                })
            >
                <Icon icon=MINUS size="14px" />
            </ControlButton>
        }
        .into_any(),
        WindowButton::Maximize => view! {
            <ControlButton
                label=Signal::derive(move || {
                    if is_maximized.get() { "Restore" } else { "Maximize" }.to_owned()
                })
                on_click=Callback::new(move |_| {
                    spawn_local(toggle_maximize_window());
                })
            >
                {move || {
                    let icon = if is_maximized.get() { COPY_SIMPLE } else { SQUARE };
                    view! { <Icon icon=icon size="12px" /> }
                }}
            </ControlButton>
        }
        .into_any(),
        WindowButton::Close => view! {
            <ControlButton
                class="hover:bg-destructive hover:text-white"
                label="Close"
                on_click=Callback::new(move |_| {
                    spawn_local(close_window());
                })
            >
                <Icon icon=X size="14px" />
            </ControlButton>
        }
        .into_any(),
    }
}

#[component]
fn ControlButton(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] on_click: Callback<()>,
    #[prop(optional, into)] class: Signal<String>,
    children: ChildrenFn,
) -> impl IntoView {
    let children = StoredValue::new(children);

    view! {
        <button
            type="button"
            aria-label=move || label.get()
            on:click=move |_| on_click.run(())
            class=move || {
                cn!(
                    "flex h-full w-11 items-center justify-center outline-none transition-colors hover:bg-sidebar-accent hover:text-sidebar-accent-foreground focus-visible:ring-1 focus-visible:ring-ring focus-visible:ring-inset",
                    class.get(),
                )
            }
        >
            {children.with_value(|c| c())}
        </button>
    }
}
