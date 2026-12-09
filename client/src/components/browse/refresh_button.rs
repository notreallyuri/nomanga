use leptos::prelude::*;
use phosphor_leptos::{ARROW_CLOCKWISE, Icon};

use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::tooltip::*;

#[component]
pub fn RefreshButton(#[prop(into)] busy: Signal<bool>, on_refresh: Callback<()>) -> impl IntoView {
    view! {
        <Tooltip>
            <TooltipTrigger>
                <Button
                    size=ButtonSize::Icon
                    variant=ButtonVariant::Outline
                    attr:aria-label="Refresh"
                    disabled=busy
                    on_click=Callback::new(move |_| on_refresh.run(()))
                >
                    <Icon
                        icon=ARROW_CLOCKWISE
                        attr:class=move || if busy.get() { "animate-spin" } else { "" }
                    />
                </Button>
            </TooltipTrigger>
            <TooltipContent>"Refresh"</TooltipContent>
        </Tooltip>
    }
}
