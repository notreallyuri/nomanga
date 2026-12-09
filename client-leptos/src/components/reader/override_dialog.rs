use leptos::prelude::*;
use leptos::task::spawn_local;
use nocomponents::primitives::tabs::{TabsListVariants, use_tabs};
use nomanga_dto::settings::reader::{PageLayout, ReaderOverride, ReadingDirection, ZoomBehavior};

use crate::components::nc::dialog::*;
use crate::components::nc::label::Label;
use crate::components::nc::select::*;
use crate::components::nc::skeleton::Skeleton;
use crate::components::nc::tabs::{Tabs, TabsList, TabsTrigger};
use crate::services::reader::{
    manga_override, set_manga_override, set_source_override, source_override,
};

const INHERIT: &str = "inherit";

const LAYOUTS: [(&str, &str); 3] = [
    ("SinglePage", "Single page"),
    ("DoublePage", "Double page"),
    ("VerticalScroll", "Vertical scroll"),
];

const DIRECTIONS: [(&str, &str); 2] = [
    ("LeftToRight", "Left to right"),
    ("RightToLeft", "Right to left"),
];

const ZOOMS: [(&str, &str); 4] = [
    ("FitWidth", "Fit width"),
    ("FitHeight", "Fit height"),
    ("ActualSize", "Actual size"),
    ("Manual", "Manual"),
];

fn layout_from(value: &str) -> Option<PageLayout> {
    match value {
        "SinglePage" => Some(PageLayout::SinglePage),
        "DoublePage" => Some(PageLayout::DoublePage),
        "VerticalScroll" => Some(PageLayout::VerticalScroll),
        _ => None,
    }
}

fn layout_value(layout: PageLayout) -> &'static str {
    match layout {
        PageLayout::SinglePage => "SinglePage",
        PageLayout::DoublePage => "DoublePage",
        PageLayout::VerticalScroll => "VerticalScroll",
    }
}

fn direction_from(value: &str) -> Option<ReadingDirection> {
    match value {
        "LeftToRight" => Some(ReadingDirection::LeftToRight),
        "RightToLeft" => Some(ReadingDirection::RightToLeft),
        _ => None,
    }
}

fn direction_value(direction: ReadingDirection) -> &'static str {
    match direction {
        ReadingDirection::LeftToRight => "LeftToRight",
        ReadingDirection::RightToLeft => "RightToLeft",
    }
}

fn zoom_from(value: &str) -> Option<ZoomBehavior> {
    match value {
        "FitWidth" => Some(ZoomBehavior::FitWidth),
        "FitHeight" => Some(ZoomBehavior::FitHeight),
        "ActualSize" => Some(ZoomBehavior::ActualSize),
        "Manual" => Some(ZoomBehavior::Manual),
        _ => None,
    }
}

fn zoom_value(zoom: ZoomBehavior) -> &'static str {
    match zoom {
        ZoomBehavior::FitWidth => "FitWidth",
        ZoomBehavior::FitHeight => "FitHeight",
        ZoomBehavior::ActualSize => "ActualSize",
        ZoomBehavior::Manual => "Manual",
    }
}

/// Which level an override is being edited at. The two are stored separately,
/// and the manga one wins where both are set.
#[derive(Clone, Copy, PartialEq)]
enum Level {
    Manga,
    Source,
}

#[component]
pub fn ReaderOverrideDialog(
    #[prop(into)] source_id: String,
    #[prop(into)] manga_id: String,
    open: RwSignal<bool>,
    #[prop(optional)] on_saved: Option<Callback<()>>,
) -> impl IntoView {
    let entry = StoredValue::new((source_id, manga_id));

    view! {
        <Dialog open=open>
            <DialogPortal>
                <DialogHeader>
                    <DialogTitle>"Reader settings"</DialogTitle>
                    <DialogDescription>
                        "Override the global defaults for this title or source. \u{201c}Inherit\u{201d} falls back to the level above (source, then global)."
                    </DialogDescription>
                </DialogHeader>

                {move || {
                    if !open.get() {
                        return ().into_any();
                    }

                    view! { <Body entry=entry on_saved=on_saved /> }.into_any()
                }}
            </DialogPortal>
        </Dialog>
    }
}

#[component]
fn Body(entry: StoredValue<(String, String)>, on_saved: Option<Callback<()>>) -> impl IntoView {
    let level = RwSignal::new(Level::Manga);
    let tab = RwSignal::new("manga".to_owned());

    Effect::new(move |_| {
        let next = if tab.get() == "source" {
            Level::Source
        } else {
            Level::Manga
        };

        if level.get_untracked() != next {
            level.set(next);
        }
    });

    view! {
        <Tabs default_value="manga">
            <TabSync tab=tab />
            <TabsList variant=TabsListVariants::Line class="w-full">
                <TabsTrigger value="manga">"This title"</TabsTrigger>
                <TabsTrigger value="source">"Whole source"</TabsTrigger>
            </TabsList>
        </Tabs>

        {move || {
            // Keyed on the level so switching tabs builds a fresh panel: each
            // one loads its own override, and reusing the form would show the
            // other level's values until the fetch came back.
            match level.get() {
                Level::Manga => view! { <Panel entry=entry level=Level::Manga on_saved=on_saved /> },
                Level::Source => view! { <Panel entry=entry level=Level::Source on_saved=on_saved /> },
            }
        }}
    }
}

#[component]
fn TabSync(tab: RwSignal<String>) -> impl IntoView {
    let ctx = use_tabs();

    Effect::new(move |_| {
        let next = ctx.current_tab.get();
        if tab.get_untracked() != next {
            tab.set(next);
        }
    });
}

#[component]
fn Panel(
    entry: StoredValue<(String, String)>,
    level: Level,
    on_saved: Option<Callback<()>>,
) -> impl IntoView {
    let over = RwSignal::new(None::<ReaderOverride>);

    let (source_id, manga_id) = entry.get_value();
    spawn_local(async move {
        let loaded = match level {
            Level::Manga => manga_override(&source_id, &manga_id).await,
            Level::Source => source_override(&source_id).await,
        };

        over.try_set(Some(loaded.unwrap_or_default()));
    });

    // Every change is written straight through, the way the rest of settings
    // behaves -- there is no Save button to press.
    let save = move |next: ReaderOverride| {
        over.set(Some(next.clone()));

        let (source_id, manga_id) = entry.get_value();
        spawn_local(async move {
            let _ = match level {
                Level::Manga => set_manga_override(&source_id, &manga_id, &next).await,
                Level::Source => set_source_override(&source_id, &next).await,
            };

            if let Some(on_saved) = on_saved {
                on_saved.try_run(());
            }
        });
    };

    view! {
        {move || {
            let Some(current) = over.get() else {
                return view! {
                    <div class="space-y-3 py-1">
                        <Skeleton class="h-9 w-full" />
                        <Skeleton class="h-9 w-full" />
                        <Skeleton class="h-9 w-full" />
                    </div>
                }
                    .into_any();
            };

            let layout = current.page_layout.map(layout_value).unwrap_or(INHERIT);
            let direction = current.reading_direction.map(direction_value).unwrap_or(INHERIT);
            let zoom = current.zoom_behavior.map(zoom_value).unwrap_or(INHERIT);

            view! {
                <div class="space-y-3 py-1">
                    <Field
                        label="Page layout"
                        options=LAYOUTS.to_vec()
                        selected=layout.to_owned()
                        on_pick=Callback::new(move |value: String| {
                            let mut next = over.get_untracked().unwrap_or_default();
                            next.page_layout = layout_from(&value);
                            save(next);
                        })
                    />
                    <Field
                        label="Reading direction"
                        options=DIRECTIONS.to_vec()
                        selected=direction.to_owned()
                        on_pick=Callback::new(move |value: String| {
                            let mut next = over.get_untracked().unwrap_or_default();
                            next.reading_direction = direction_from(&value);
                            save(next);
                        })
                    />
                    <Field
                        label="Zoom"
                        options=ZOOMS.to_vec()
                        selected=zoom.to_owned()
                        on_pick=Callback::new(move |value: String| {
                            let mut next = over.get_untracked().unwrap_or_default();
                            next.zoom_behavior = zoom_from(&value);
                            save(next);
                        })
                    />
                </div>
            }
                .into_any()
        }}
    }
}

#[component]
fn Field(
    label: &'static str,
    options: Vec<(&'static str, &'static str)>,
    selected: String,
    on_pick: Callback<String>,
) -> impl IntoView {
    let value = RwSignal::new(Some(selected.clone()));
    let initial = StoredValue::new(selected);
    let options = StoredValue::new(options);

    Effect::new(move |_| {
        let Some(next) = value.get() else {
            return;
        };

        if next != initial.get_value() {
            initial.set_value(next.clone());
            on_pick.run(next);
        }
    });

    view! {
        <div class="flex items-center justify-between gap-4">
            <Label>{label}</Label>
            <Select
                value=value
                class="w-44 shrink-0"
                items=std::iter::once((INHERIT.to_owned(), "Inherit".to_owned()))
                    .chain(
                        options
                            .get_value()
                            .into_iter()
                            .map(|(value, label)| (value.to_owned(), label.to_owned())),
                    )
                    .collect()
            >
                <SelectTrigger class="w-full">
                    <SelectValue placeholder="Inherit" />
                </SelectTrigger>
                <SelectPortal>
                    <SelectContent>
                        <SelectItem value=INHERIT>"Inherit"</SelectItem>
                        {move || {
                            options
                                .get_value()
                                .into_iter()
                                .map(|(value, label)| {
                                    view! { <SelectItem value=value>{label}</SelectItem> }
                                })
                                .collect_view()
                        }}
                    </SelectContent>
                </SelectPortal>
            </Select>
        </div>
    }
}
