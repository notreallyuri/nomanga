use leptos::prelude::*;
use phosphor_leptos::{GLOBE, Icon};

#[component]
pub fn SourceIcon(
    #[prop(default = None)] url: Option<String>,
    name: String,
    #[prop(optional, into)] class: String,
    #[prop(default = 20)] icon_size: u32,
) -> impl IntoView {
    let failed = RwSignal::new(false);
    let src = url.clone().unwrap_or_default();
    let missing = src.is_empty();
    let fallback_class =
        format!("flex shrink-0 items-center justify-center rounded bg-muted {class}");
    let img_class = format!("shrink-0 rounded object-cover {class}");
    let size = format!("{icon_size}px");

    view! {
        <Show
            when=move || missing || failed.get()
            fallback={
                let src = src.clone();
                let name = name.clone();
                let img_class = img_class.clone();
                move || {
                    view! {
                        <img
                            src=src.clone()
                            alt=format!("{} icon", name)
                            class=img_class.clone()
                            on:error=move |_| failed.set(true)
                        />
                    }
                }
            }
        >
            <div class=fallback_class.clone()>
                <span class="text-muted-foreground">
                    <Icon icon=GLOBE size=size.clone() />
                </span>
                <span class="sr-only">{name.clone()}</span>
            </div>
        </Show>
    }
}
