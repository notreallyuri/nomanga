use leptos::prelude::*;
use nocomponents::cn;
use phosphor_leptos::{IMAGE_BROKEN, Icon};

use crate::services::image::source_image_url;

/// The failure is remembered as the URL that failed, not as a flag: these are
/// reused across navigations, and a bare boolean would keep reporting the
/// previous cover's error for the next series.
#[component]
pub fn CoverImage(
    #[prop(into)] source_id: String,
    #[prop(into)] url: String,
    #[prop(optional, into)] alt: String,
    #[prop(optional, into)] class: Signal<String>,
    #[prop(default = 20)] icon_size: u32,
) -> impl IntoView {
    let resolved = source_image_url(&source_id, &url, true);
    let failed = RwSignal::new(None::<String>);

    let src = StoredValue::new(resolved.clone());
    let alt = StoredValue::new(alt);
    let size = format!("{icon_size}px");

    let broken = Signal::derive(move || {
        let src = src.get_value();
        src.is_empty() || failed.get().is_some_and(|url| url == src)
    });

    view! {
        <Show
            when=move || broken.get()
            fallback=move || {
                view! {
                    <img
                        src=src.get_value()
                        alt=alt.get_value()
                        decoding="async"
                        loading="lazy"
                        class=move || class.get()
                        on:error=move |_| failed.set(Some(src.get_value()))
                    />
                }
            }
        >
            <div class=move || {
                cn!("flex items-center justify-center bg-muted text-muted-foreground", class.get())
            }>
                <Icon icon=IMAGE_BROKEN size=size.clone() />
                <Show when=move || !alt.with_value(String::is_empty)>
                    <span class="sr-only">{move || alt.get_value()}</span>
                </Show>
            </div>
        </Show>
    }
}
