use leptos::prelude::*;
use nomanga_dto::settings::reader::{PageLayout, ReadingDirection, ZoomBehavior};

use crate::components::settings::components::{SettingGroup, SettingSelect, SettingSwitch};
use crate::services::settings::SettingsStore;

const PAGE_LAYOUTS: [PageLayout; 3] = [
    PageLayout::SinglePage,
    PageLayout::DoublePage,
    PageLayout::VerticalScroll,
];

const DIRECTIONS: [ReadingDirection; 2] =
    [ReadingDirection::LeftToRight, ReadingDirection::RightToLeft];

const ZOOMS: [ZoomBehavior; 4] = [
    ZoomBehavior::FitWidth,
    ZoomBehavior::FitHeight,
    ZoomBehavior::ActualSize,
    ZoomBehavior::Manual,
];

fn layout_name(layout: PageLayout) -> &'static str {
    match layout {
        PageLayout::SinglePage => "SinglePage",
        PageLayout::DoublePage => "DoublePage",
        PageLayout::VerticalScroll => "VerticalScroll",
    }
}

fn layout_label(layout: PageLayout) -> &'static str {
    match layout {
        PageLayout::SinglePage => "Single Page",
        PageLayout::DoublePage => "Double Page",
        PageLayout::VerticalScroll => "Vertical Scroll",
    }
}

fn direction_name(direction: ReadingDirection) -> &'static str {
    match direction {
        ReadingDirection::LeftToRight => "LeftToRight",
        ReadingDirection::RightToLeft => "RightToLeft",
    }
}

fn direction_label(direction: ReadingDirection) -> &'static str {
    match direction {
        ReadingDirection::LeftToRight => "Left to Right",
        ReadingDirection::RightToLeft => "Right to Left",
    }
}

fn zoom_name(zoom: ZoomBehavior) -> &'static str {
    match zoom {
        ZoomBehavior::FitWidth => "FitWidth",
        ZoomBehavior::FitHeight => "FitHeight",
        ZoomBehavior::ActualSize => "ActualSize",
        ZoomBehavior::Manual => "Manual",
    }
}

fn zoom_label(zoom: ZoomBehavior) -> &'static str {
    match zoom {
        ZoomBehavior::FitWidth => "Fit Width",
        ZoomBehavior::FitHeight => "Fit Height",
        ZoomBehavior::ActualSize => "Actual Size",
        ZoomBehavior::Manual => "Manual",
    }
}

#[component]
pub fn ReaderSection() -> impl IntoView {
    let store = SettingsStore::expect();

    view! {
        <SettingGroup title="Display">
            <SettingSelect
                label="Page Layout"
                value=store
                    .bind_text(
                        |s| layout_name(s.reader.page_layout),
                        |s, v| {
                            s.reader.page_layout = PAGE_LAYOUTS
                                .into_iter()
                                .find(|l| layout_name(*l) == v)
                                .unwrap_or_default()
                        },
                    )
                options=PAGE_LAYOUTS.into_iter().map(|l| (layout_name(l), layout_label(l))).collect()
            />
            <SettingSelect
                label="Reading Direction"
                value=store
                    .bind_text(
                        |s| direction_name(s.reader.reading_direction),
                        |s, v| {
                            s.reader.reading_direction = DIRECTIONS
                                .into_iter()
                                .find(|d| direction_name(*d) == v)
                                .unwrap_or_default()
                        },
                    )
                options=DIRECTIONS
                    .into_iter()
                    .map(|d| (direction_name(d), direction_label(d)))
                    .collect()
            />
        </SettingGroup>

        <SettingGroup title="Zoom">
            <SettingSelect
                label="Zoom Behavior"
                value=store
                    .bind_text(
                        |s| zoom_name(s.reader.zoom_behavior),
                        |s, v| {
                            s.reader.zoom_behavior = ZOOMS
                                .into_iter()
                                .find(|z| zoom_name(*z) == v)
                                .unwrap_or_default()
                        },
                    )
                options=ZOOMS.into_iter().map(|z| (zoom_name(z), zoom_label(z))).collect()
            />
            <SettingSwitch
                label="Remember zoom"
                description="Keep the same zoom level when switching chapters"
                checked=store.bind(|s| s.reader.remember_zoom, |s, v| s.reader.remember_zoom = v)
            />
        </SettingGroup>
    }
}
