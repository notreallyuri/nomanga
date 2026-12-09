use crate::icons::nc::icon::Icon;
use nocomponents::cn;
use leptos::prelude::*;

#[component]
pub fn Minus(#[prop(optional, into)] class: Signal<String>) -> impl IntoView {
    view! {
        <Icon view_box="0 0 24 24" stroke_width=2.0 class=move || cn!("size-[var(--icon-size,1rem)]", class.get())>
            <path d="M5 12h14" />
        </Icon>
    }
}
