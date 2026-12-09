pub mod chapter_table;
pub mod cover_image;
pub mod grid;

pub use cover_image::CoverImage;
pub use grid::{MangaGrid, MangaGridSkeleton, MangaRow};

use leptos::prelude::*;
use nomanga_dto::settings::appearance::CoverStyle;
use phosphor_leptos::{EYE_SLASH, IMAGE_BROKEN, Icon};

use crate::routes::paths::manga_path;
use crate::services::image::source_image_url;
use crate::services::settings::SettingsStore;
use crate::services::sources::Sources;

pub fn cover_class(style: CoverStyle) -> &'static str {
    match style {
        CoverStyle::Default => {
            "rounded-[calc(var(--radius)*0.4)] border border-foreground/15 shadow-[2px_2px_0_var(--panel-shadow)]"
        }
        CoverStyle::Rounded => "rounded-lg border border-foreground/12",
        CoverStyle::Border => {
            "rounded-none border-2 border-foreground/75 shadow-[3px_3px_0_var(--panel-shadow)]"
        }
        CoverStyle::Shadow => {
            "rounded-[calc(var(--radius)*0.4)] shadow-[4px_6px_14px_-4px_rgba(0,0,0,0.45)]"
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum LoadState {
    Loading,
    Loaded,
    Error,
}

#[component]
pub fn MangaCard(
    source_id: String,
    manga_id: String,
    title: String,
    cover_url: String,
    #[prop(default = None)] compact_title: Option<bool>,
    #[prop(default = None)] show_title: Option<bool>,
    #[prop(default = None)] blurred: Option<bool>,
    #[prop(optional)] dimmed: bool,
    #[prop(default = None)] badge: Option<ChildrenFn>,
) -> impl IntoView {
    let appearance = SettingsStore::expect().appearance();
    let sources = Sources::expect();

    let preference_blur = {
        let source_id = source_id.clone();
        Signal::derive(move || {
            sources
                .preference(&source_id)
                .map(|p| p.blur_covers)
                .unwrap_or(false)
        })
    };

    let title_visible =
        Signal::derive(move || show_title.unwrap_or_else(|| appearance.get().show_titles));
    let compact =
        Signal::derive(move || compact_title.unwrap_or_else(|| appearance.get().compact_mode));
    let blur = Signal::derive(move || blurred.unwrap_or_else(|| preference_blur.get()));

    let navigate = leptos_router::hooks::use_navigate();
    let href = manga_path(&source_id, &manga_id);
    let target = href.clone();

    let url = source_image_url(&source_id, &cover_url, true);
    let card_title = StoredValue::new(title);

    view! {
        <a
            href=href
            class=move || {
                if dimmed {
                    "group block focus-visible:outline-none opacity-60 hover:opacity-100"
                } else {
                    "group block focus-visible:outline-none"
                }
            }
            on:click=move |ev: leptos::ev::MouseEvent| {
                if ev.ctrl_key() || ev.meta_key() {
                    return;
                }
                ev.prevent_default();
                navigate(&target, Default::default());
            }
        >
            <Cover
                url=url
                title=card_title.get_value()
                blurred=blur
                title_visible=title_visible
                cover_style=Signal::derive(move || appearance.get().cover_style)
                badge=badge
            />

            <Show when=move || title_visible.get()>
                <p
                    class=move || {
                        if compact.get() {
                            "leading-tight mt-1.5 line-clamp-1 text-xs"
                        } else {
                            "leading-tight mt-2 line-clamp-2 text-sm"
                        }
                    }
                    title=card_title.get_value()
                >
                    {move || card_title.get_value()}
                </p>
            </Show>
        </a>
    }
}

#[component]
fn Cover(
    url: String,
    title: String,
    blurred: Signal<bool>,
    title_visible: Signal<bool>,
    cover_style: Signal<CoverStyle>,
    #[prop(default = None)] badge: Option<ChildrenFn>,
) -> impl IntoView {
    let state = RwSignal::new(if url.is_empty() {
        LoadState::Error
    } else {
        LoadState::Loading
    });

    let src = url.clone();
    let title = StoredValue::new(title);

    view! {
        <div class=move || {
            format!(
                "relative aspect-2/3 overflow-hidden bg-muted ring-offset-2 ring-offset-background transition-all duration-200 group-hover:-translate-y-0.5 group-focus-visible:ring-2 group-focus-visible:ring-ring {}",
                cover_class(cover_style.get()),
            )
        }>
            <Show when=move || state.get() != LoadState::Error>
                <img
                    src=src.clone()
                    alt=""
                    decoding="async"
                    loading="lazy"
                    class=move || {
                        let visibility = if state.get() == LoadState::Loading {
                            "opacity-0"
                        } else {
                            "opacity-100"
                        };
                        let blur = if blurred.get() {
                            " blur-lg group-hover:blur-none"
                        } else {
                            ""
                        };
                        format!(
                            "h-full w-full object-cover transition-all duration-300 group-hover:scale-105 {visibility}{blur}",
                        )
                    }
                    on:load=move |_| state.set(LoadState::Loaded)
                    on:error=move |_| state.set(LoadState::Error)
                />
            </Show>

            <Show when=move || state.get() == LoadState::Loading>
                <div class="absolute inset-0 animate-pulse bg-muted" />
            </Show>

            <Show when=move || state.get() == LoadState::Error>
                <div class="absolute inset-0 flex flex-col items-center justify-center gap-2 p-3 text-center">
                    <span class="text-muted-foreground">
                        <Icon icon=IMAGE_BROKEN size="24px" />
                    </span>
                    <Show when=move || !title_visible.get()>
                        <p class="line-clamp-3 text-muted-foreground text-xs leading-tight">
                            {move || title.get_value()}
                        </p>
                    </Show>
                </div>
            </Show>

            <Show when=move || blurred.get() && state.get() == LoadState::Loaded>
                <div class="absolute inset-0 flex items-center justify-center opacity-70 transition-opacity group-hover:opacity-0">
                    <span class="text-foreground drop-shadow">
                        <Icon icon=EYE_SLASH size="20px" />
                    </span>
                </div>
            </Show>

            {badge.map(|badge| view! { <div class="absolute top-1.5 right-1.5">{badge()}</div> })}
        </div>
    }
}

#[component]
pub fn UnreadBadge(#[prop(into)] count: Signal<i32>) -> impl IntoView {
    view! {
        <Show when=move || { count.get() > 0 }>
            <span class="rounded-[calc(var(--radius)*0.45)] border border-ink/30 bg-primary px-1.5 py-0.5 font-mono font-semibold text-[11px] text-primary-foreground tabular-nums shadow-[2px_2px_0_var(--panel-shadow)]">
                {move || {
                    let count = count.get();
                    if count > 99 { "99+".to_owned() } else { count.to_string() }
                }}
            </span>
        </Show>
    }
}
