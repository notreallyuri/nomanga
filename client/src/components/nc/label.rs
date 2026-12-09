use nocomponents::cn;
use nocomponents::utils::form::non_empty;
use leptos::prelude::*;

#[component]
pub fn Label(
    #[prop(optional, into)] class: Signal<String>,
    #[prop(optional, into)] html_for: Signal<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <label
            data-slot="label"
            for=move || non_empty(html_for)
            class=move || {
                cn!(
                    "flex items-center gap-2 text-sm leading-none font-medium select-none group-data-[disabled=true]:pointer-events-none group-data-[disabled=true]:opacity-50 peer-disabled:cursor-not-allowed peer-disabled:opacity-50", &class.get()
                )
            }
        >
            {children()}
        </label>
    }
}
