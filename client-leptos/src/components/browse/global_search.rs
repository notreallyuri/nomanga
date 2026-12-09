use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use nocomponents::cn;
use nomanga_core::extension::source::SourceInfo;
use phosphor_leptos::{ARROW_RIGHT, ARROWS_CLOCKWISE, Icon};

use crate::components::browse::{BrowseCard, ScrollRow};
use crate::components::nc::badge::{Badge, BadgeVariant};
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::skeleton::Skeleton;
use crate::components::source_icon::SourceIcon;
use crate::routes::paths::{browse_source_path, encode_segment};
use crate::services::browse::PagedList;
use crate::services::settings::SettingsStore;

/// The same term put to every source at once. One row each, first page only.
#[component]
pub fn GlobalSearch(sources: Vec<SourceInfo>, term: String) -> impl IntoView {
    let appearance = SettingsStore::expect().appearance();
    let compact = Signal::derive(move || appearance.get().compact_mode);

    if sources.is_empty() {
        return view! {
            <p class="py-16 text-center text-muted-foreground text-sm">
                "Every enabled source is hidden from search. Turn one back on in Settings → Sources."
            </p>
        }
        .into_any();
    }

    let term = StoredValue::new(term);

    view! {
        <div class=move || if compact.get() { "space-y-6" } else { "space-y-8" }>
            {sources
                .into_iter()
                .map(|info| view! { <SourceResults info=info term=term.get_value() /> })
                .collect_view()}
        </div>
    }
    .into_any()
}

#[component]
fn SourceResults(info: SourceInfo, term: String) -> impl IntoView {
    let appearance = SettingsStore::expect().appearance();
    let compact = Signal::derive(move || appearance.get().compact_mode);

    // No filters by design: they are declared per source and share no
    // vocabulary, so there is nothing meaningful to fan out. The per-source page
    // behind "View all" is where filters apply.
    let list = PagedList::search(info.id.clone(), term.clone(), Vec::new());

    let navigate = StoredValue::new(use_navigate());
    let source_id = StoredValue::new(info.id.clone());
    let href = format!(
        "{}?q={}",
        browse_source_path(&info.id),
        encode_segment(&term)
    );

    let items = Signal::derive(move || list.items.get());

    view! {
        <section class="min-w-0">
            <div class="mb-2 flex items-center gap-2">
                <SourceIcon
                    url=info.icon_url.clone()
                    name=info.name.clone()
                    class="size-6 shrink-0"
                />

                <h3 class="truncate font-heading font-semibold">{info.name.clone()}</h3>

                <Show when={
                    let nsfw = info.nsfw;
                    move || nsfw
                }>
                    <Badge class="shrink-0" variant=BadgeVariant::Destructive>
                        "18+"
                    </Badge>
                </Show>

                <div class="ml-auto shrink-0">
                    <Show when=move || !items.get().is_empty()>
                        <Button
                            size=ButtonSize::Sm
                            variant=ButtonVariant::Ghost
                            on_click=Callback::new({
                                let href = href.clone();
                                move |_| {
                                    navigate
                                        .with_value(|navigate| {
                                            navigate(&href, Default::default())
                                        })
                                }
                            })
                        >
                            "View all"
                            <Icon icon=ARROW_RIGHT />
                        </Button>
                    </Show>
                </div>
            </div>

            {move || {
                if !list.settled.get() {
                    return view! { <RowSkeleton compact=compact /> }.into_any();
                }

                if let Some(error) = list.error.get() {
                    return view! {
                        <div class="flex items-center gap-3 rounded-md border border-border border-dashed px-3 py-2.5">
                            <p class="min-w-0 flex-1 truncate text-destructive text-sm">{error}</p>
                            <Button
                                size=ButtonSize::Sm
                                variant=ButtonVariant::Outline
                                disabled=list.loading
                                on_click=Callback::new(move |_| list.retry())
                            >
                                <span class=move || {
                                    if list.loading.get() { "animate-spin" } else { "" }
                                }>
                                    <Icon icon=ARROWS_CLOCKWISE />
                                </span>
                                "Retry"
                            </Button>
                        </div>
                    }
                        .into_any();
                }

                let items = items.get();
                if items.is_empty() {
                    return view! { <p class="px-1 text-muted-foreground text-sm">"No results"</p> }
                        .into_any();
                }

                view! {
                    <ScrollRow content_class=Signal::derive(move || {
                        cn!(
                            "grid-rows-1 justify-start",
                            if compact.get() { "gap-x-3" } else { "gap-x-4" },
                        )
                            .to_string()
                    })>
                        {items
                            .into_iter()
                            .map(|item| {
                                view! {
                                    <div class=move || {
                                        cn!(
                                            "shrink-0 snap-start",
                                            if compact.get() { "w-28" } else { "w-36" },
                                        )
                                    }>
                                        <BrowseCard
                                            source_id=source_id.get_value()
                                            item=item
                                            compact_title=None
                                        />
                                    </div>
                                }
                            })
                            .collect_view()}
                    </ScrollRow>
                }
                    .into_any()
            }}
        </section>
    }
}

#[component]
fn RowSkeleton(#[prop(into)] compact: Signal<bool>) -> impl IntoView {
    view! {
        <div class=move || {
            cn!(
                "grid grid-flow-col grid-rows-1 overflow-hidden pb-2",
                if compact.get() { "gap-x-3" } else { "gap-x-4" },
            )
        }>
            {(0..10)
                .map(|_| {
                    view! {
                        <div class=move || {
                            cn!("shrink-0", if compact.get() { "w-28" } else { "w-36" })
                        }>
                            <Skeleton class="aspect-2/3 w-full" />
                        </div>
                    }
                })
                .collect_view()}
        </div>
    }
}
