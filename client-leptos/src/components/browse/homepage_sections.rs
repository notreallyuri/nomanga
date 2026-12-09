use leptos::prelude::*;
use nocomponents::cn;
use nomanga_core::data::homepage::{HomepageSection, SectionLayout};
use phosphor_leptos::{ARROW_RIGHT, Icon};

use crate::components::browse::BrowseCard;
use crate::components::browse::ScrollRow;
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::skeleton::Skeleton;
use crate::services::browse::BrowseSource;
use crate::services::settings::SettingsStore;

struct LayoutConfig {
    width: &'static str,
    compact_width: &'static str,
    rows: usize,
    rows_class: &'static str,
    dense_title: bool,
}

fn config(layout: &SectionLayout) -> LayoutConfig {
    match layout {
        SectionLayout::FeaturedRow => LayoutConfig {
            width: "w-56",
            compact_width: "w-44",
            rows: 1,
            rows_class: "grid-rows-1",
            dense_title: false,
        },
        SectionLayout::SingleRow => LayoutConfig {
            width: "w-36",
            compact_width: "w-28",
            rows: 1,
            rows_class: "grid-rows-1",
            dense_title: false,
        },
        SectionLayout::DoubleRow => LayoutConfig {
            width: "w-28",
            compact_width: "w-24",
            rows: 2,
            rows_class: "grid-rows-2",
            dense_title: true,
        },
        SectionLayout::TripleRow => LayoutConfig {
            width: "w-24",
            compact_width: "w-20",
            rows: 3,
            rows_class: "grid-rows-3",
            dense_title: true,
        },
    }
}

#[component]
pub fn HomepageSections(browse: BrowseSource, on_open_section: Callback<String>) -> impl IntoView {
    let appearance = SettingsStore::expect().appearance();
    let compact = Signal::derive(move || appearance.get().compact_mode);

    let sections = Signal::derive(move || {
        browse.homepage.with(|homepage| {
            homepage.as_ref().map(|homepage| {
                homepage
                    .sections
                    .iter()
                    .filter(|section| !section.items.is_empty())
                    .cloned()
                    .collect::<Vec<_>>()
            })
        })
    });

    view! {
        {move || {
            if let Some(err) = browse.error.get() {
                return view! { <p class="text-destructive">{err}</p> }.into_any();
            }
            let Some(sections) = sections.get() else {
                return
                view! { <HomepageSkeleton compact=compact /> }
                    .into_any();
            };
            if sections.is_empty() {
                return
                view! {
                    <p class="py-16 text-center text-muted-foreground text-sm">
                        "This source has nothing to show right now."
                    </p>
                }
                    .into_any();
            }

            view! {
                <div class=move || {
                    if compact.get() { "space-y-6" } else { "space-y-10" }
                }>
                    {sections
                        .into_iter()
                        .map(|section| {
                            view! {
                                <Section
                                    section=section
                                    source_id=browse.id()
                                    on_open=on_open_section
                                />
                            }
                        })
                        .collect_view()}
                </div>
            }
                .into_any()
        }}
    }
}

#[component]
fn Section(
    section: HomepageSection,
    source_id: String,
    on_open: Callback<String>,
) -> impl IntoView {
    let appearance = SettingsStore::expect().appearance();
    let compact = Signal::derive(move || appearance.get().compact_mode);

    let layout = config(&section.layout);
    let width = layout.width;
    let compact_width = layout.compact_width;
    let rows_class = layout.rows_class;
    let dense_title = layout.dense_title;

    let id = section.id.clone();
    let source_id = StoredValue::new(source_id);

    view! {
        <section class="min-w-0">
            <div class=move || {
                cn!(
                    "flex items-baseline justify-between gap-4", if compact.get() { "mb-2" } else { "mb-3" }
                )
            }>
                <h2 class=move || {
                    cn!("font-bold font-heading", if compact.get() { "text-lg" } else { "text-xl" })
                }>{section.title.clone()}</h2>

                <Show when={
                    let paginable = section.paginable;
                    move || paginable
                }>
                    <Button
                        size=ButtonSize::Sm
                        variant=ButtonVariant::Ghost
                        on_click=Callback::new({
                            let id = id.clone();
                            move |_| on_open.run(id.clone())
                        })
                    >
                        "View more"
                        <Icon icon=ARROW_RIGHT />
                    </Button>
                </Show>
            </div>

            <ScrollRow content_class=Signal::derive(move || {
                cn!(if compact.get() { "gap-x-3 gap-y-2" } else { "gap-x-4 gap-y-3" }, rows_class)
                    .to_string()
            })>
                {section
                    .items
                    .into_iter()
                    .map(|item| {
                        view! {
                            <div class=move || {
                                cn!(
                                    "shrink-0 snap-start",
                                    if compact.get() { compact_width } else { width },
                                )
                            }>
                                <BrowseCard
                                    source_id=source_id.get_value()
                                    item=item
                                    compact_title=dense_title.then_some(true)
                                />
                            </div>
                        }
                    })
                    .collect_view()}
            </ScrollRow>
        </section>
    }
}

/// A representative mix of layouts, so the placeholder reads like the real
/// homepage before the sections -- and their true layouts -- arrive.
#[component]
fn HomepageSkeleton(#[prop(into)] compact: Signal<bool>) -> impl IntoView {
    let layouts = [
        SectionLayout::FeaturedRow,
        SectionLayout::SingleRow,
        SectionLayout::DoubleRow,
    ];

    view! {
        <div class=move || {
            if compact.get() { "space-y-6" } else { "space-y-10" }
        }>
            {layouts
                .into_iter()
                .map(|layout| view! { <SectionSkeleton layout=layout compact=compact /> })
                .collect_view()}
        </div>
    }
}

#[component]
fn SectionSkeleton(layout: SectionLayout, #[prop(into)] compact: Signal<bool>) -> impl IntoView {
    let layout = config(&layout);
    let width = layout.width;
    let compact_width = layout.compact_width;
    let rows_class = layout.rows_class;

    // Enough cards to overflow a typical viewport at every layout width.
    let count = layout.rows * 10;

    view! {
        <section class="min-w-0">
            <Skeleton class=Signal::derive(move || {
                cn!("h-6 w-40", if compact.get() { "mb-2" } else { "mb-3" }).to_string()
            }) />

            <div class=move || {
                cn!(
                    "grid grid-flow-col overflow-hidden pb-2",
                    if compact.get() { "gap-x-3 gap-y-2" } else { "gap-x-4 gap-y-3" },
                    rows_class,
                )
            }>
                {(0..count)
                    .map(|_| {
                        view! {
                            <div class=move || {
                                cn!("shrink-0", if compact.get() { compact_width } else { width })
                            }>
                                <Skeleton class="aspect-2/3 w-full" />
                            </div>
                        }
                    })
                    .collect_view()}
            </div>
        </section>
    }
}
