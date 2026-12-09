use leptos::prelude::*;
use nocomponents::cn;
use nomanga_dto::settings::appearance::CardSize;

use crate::components::nc::skeleton::Skeleton;
use crate::services::settings::SettingsStore;

fn size_width(size: CardSize) -> &'static str {
    match size {
        CardSize::Small => "grid-cols-[repeat(auto-fill,minmax(7rem,1fr))]",
        CardSize::Medium => "grid-cols-[repeat(auto-fill,minmax(9rem,1fr))]",
        CardSize::Large => "grid-cols-[repeat(auto-fill,minmax(11rem,1fr))]",
    }
}

fn grid_class(size: Option<CardSize>, dense: bool) -> String {
    let width = match size {
        Some(size) => size_width(size),
        None if dense => size_width(CardSize::Small),
        None => size_width(CardSize::Medium),
    };
    let gap = if dense { "gap-2.5" } else { "gap-4" };

    format!("{width} {gap}")
}

/// `compact` overrides the appearance setting, for the callers that already
/// know they are drawing a dense row.
#[component]
pub fn MangaGrid(
    #[prop(default = None, into)] compact: Option<Signal<bool>>,
    #[prop(default = None)] size: Option<CardSize>,
    children: Children,
) -> impl IntoView {
    let appearance = SettingsStore::expect().appearance();
    let dense = Signal::derive(move || match compact {
        Some(compact) => compact.get(),
        None => appearance.get().compact_mode,
    });

    view! {
        <div class=move || cn!("grid", grid_class(size, dense.get()))>{children()}</div>
    }
}

#[component]
pub fn MangaGridSkeleton(
    #[prop(default = 12)] count: usize,
    #[prop(default = None, into)] compact: Option<Signal<bool>>,
    #[prop(default = None)] size: Option<CardSize>,
) -> impl IntoView {
    let appearance = SettingsStore::expect().appearance();
    let dense = Signal::derive(move || match compact {
        Some(compact) => compact.get(),
        None => appearance.get().compact_mode,
    });
    let tight = Signal::derive(move || match size {
        Some(size) => size == CardSize::Small,
        None => dense.get(),
    });

    view! {
        <MangaGrid compact=dense size=size>
            {(0..count)
                .map(|_| {
                    view! {
                        <div>
                            <Skeleton class="aspect-2/3" />
                            <Show when=move || appearance.get().show_titles>
                                <Skeleton class=move || {
                                    cn!(
                                        "h-3",
                                        if tight.get() { "mt-1.5 w-2/3" } else { "mt-2 w-4/5" },
                                    )
                                } />
                            </Show>
                        </div>
                    }
                })
                .collect_view()}
        </MangaGrid>
    }
}

#[component]
pub fn MangaRow(children: Children) -> impl IntoView {
    view! {
        <div class="min-w-0">
            <div class="flex gap-4 overflow-x-auto pb-2">{children()}</div>
        </div>
    }
}
