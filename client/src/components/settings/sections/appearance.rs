use leptos::children::ViewFn;
use leptos::prelude::*;
use nomanga_dto::settings::appearance::{
    CardSize, CoverStyle, LibraryLayout, RADIUS_MAX, RADIUS_MIN, RADIUS_STEP, Theme as ColorTheme,
    ThemeDarkMode,
};

use crate::components::settings::components::{
    SettingGroup, SettingSelect, SettingSlider, SettingSwitch, VisualOption, VisualOptions,
};
use crate::providers::AppTheme;
use crate::providers::theme::{
    COLOR_THEMES, DARK_MODES, color_label, color_name, mode_label, mode_name, trim,
};
use crate::services::settings::SettingsStore;

#[component]
pub fn AppearanceSection() -> impl IntoView {
    let theme = AppTheme::expect();
    let store = SettingsStore::expect();
    let appearance = store.appearance();

    let cover_styles = COVER_STYLES
        .into_iter()
        .map(|style| VisualOption {
            value: cover_style_name(style),
            label: cover_style_name(style),
            preview: ViewFn::from(move || view! { <CoverPreview style=style /> }),
        })
        .collect::<Vec<_>>();

    let modes = DARK_MODES
        .into_iter()
        .map(|mode| VisualOption {
            value: mode_name(mode),
            label: mode_label(mode),
            preview: ViewFn::from(move || view! { <ModePreview mode=mode /> }),
        })
        .collect::<Vec<_>>();

    let colors = COLOR_THEMES
        .into_iter()
        .map(|color| VisualOption {
            value: color_name(color),
            label: color_label(color),
            preview: ViewFn::from(move || view! { <ThemePreview color=color /> }),
        })
        .collect::<Vec<_>>();

    view! {
        <SettingGroup title="Theme">
            <VisualOptions
                label="Mode"
                description="Follow the system or pick one"
                value=Signal::derive(move || mode_name(theme.mode().get()))
                on_change=Callback::new(move |name: &'static str| {
                    let mode = DARK_MODES
                        .into_iter()
                        .find(|m| mode_name(*m) == name)
                        .unwrap_or_default();
                    theme.set_mode(mode)
                })
                options=modes
            />
            <VisualOptions
                label="Colour"
                description="Accent colour scheme"
                value=Signal::derive(move || color_name(theme.color().get()))
                on_change=Callback::new(move |name: &'static str| {
                    let color = COLOR_THEMES
                        .into_iter()
                        .find(|c| color_name(*c) == name)
                        .unwrap_or_default();
                    theme.set_color(color)
                })
                options=colors
            />
            <SettingSlider
                label="Corner rounding"
                description="How round corners are throughout the app"
                value=store.bind_debounced(|s| s.appearance.radius, |s, v| s.appearance.radius = v)
                min=RADIUS_MIN
                max=RADIUS_MAX
                step=RADIUS_STEP
                format=Callback::new(|radius: f32| format!("{}rem", trim(radius)))
            />
        </SettingGroup>

        <SettingGroup title="Covers & grids">
            <SettingSwitch
                label="Show titles"
                description="Display manga titles under their covers"
                checked=store.bind(|s| s.appearance.show_titles, |s, v| s.appearance.show_titles = v)
            />
            <SettingSwitch
                label="Compact mode"
                description="Tighter spacing between covers and smaller titles"
                checked=store
                    .bind(|s| s.appearance.compact_mode, |s, v| s.appearance.compact_mode = v)
            />
            <VisualOptions
                label="Cover style"
                description="How covers are framed"
                value=Signal::derive(move || cover_style_name(appearance.get().cover_style))
                on_change=Callback::new(move |name: &'static str| {
                    let style = COVER_STYLES
                        .into_iter()
                        .find(|c| cover_style_name(*c) == name)
                        .unwrap_or_default();
                    store.update(move |s| s.appearance.cover_style = style);
                })
                options=cover_styles
            />
            <SettingSelect
                label="Card size"
                description="Cover size in the library grid — smaller fits more per row"
                value=store
                    .bind_text(
                        |s| card_size_name(s.appearance.card_size),
                        |s, v| {
                            s.appearance.card_size = CARD_SIZES
                                .into_iter()
                                .find(|c| card_size_name(*c) == v)
                                .unwrap_or_default()
                        },
                    )
                options=CARD_SIZES.into_iter().map(|c| (card_size_name(c), card_size_name(c))).collect()
            />
        </SettingGroup>

        <SettingGroup title="Library appearance">
            <SettingSelect
                label="Layout"
                description="Cover grid or a compact list"
                value=store
                    .bind_text(
                        |s| layout_name(s.appearance.library_layout),
                        |s, v| {
                            s.appearance.library_layout = LAYOUTS
                                .into_iter()
                                .find(|l| layout_name(*l) == v)
                                .unwrap_or_default()
                        },
                    )
                options=LAYOUTS.into_iter().map(|l| (layout_name(l), layout_name(l))).collect()
            />
            <SettingSwitch
                label="Unread badges"
                description="Show the unread-count badge on library covers"
                checked=store
                    .bind(
                        |s| s.appearance.show_unread_badge,
                        |s, v| s.appearance.show_unread_badge = v,
                    )
            />
        </SettingGroup>
    }
}

const COVER_STYLES: [CoverStyle; 4] = [
    CoverStyle::Default,
    CoverStyle::Rounded,
    CoverStyle::Border,
    CoverStyle::Shadow,
];

const CARD_SIZES: [CardSize; 3] = [CardSize::Small, CardSize::Medium, CardSize::Large];

const LAYOUTS: [LibraryLayout; 2] = [LibraryLayout::Grid, LibraryLayout::List];

fn cover_style_name(style: CoverStyle) -> &'static str {
    match style {
        CoverStyle::Default => "Default",
        CoverStyle::Rounded => "Rounded",
        CoverStyle::Border => "Border",
        CoverStyle::Shadow => "Shadow",
    }
}

fn cover_style_class(style: CoverStyle) -> &'static str {
    match style {
        CoverStyle::Default => "rounded-none",
        CoverStyle::Rounded => "rounded-md",
        CoverStyle::Border => "rounded-none border-2 border-foreground/40",
        CoverStyle::Shadow => "rounded-none shadow-black/40 shadow-lg",
    }
}

fn card_size_name(size: CardSize) -> &'static str {
    match size {
        CardSize::Small => "Small",
        CardSize::Medium => "Medium",
        CardSize::Large => "Large",
    }
}

fn layout_name(layout: LibraryLayout) -> &'static str {
    match layout {
        LibraryLayout::Grid => "Grid",
        LibraryLayout::List => "List",
    }
}

#[component]
fn CoverPreview(style: CoverStyle) -> impl IntoView {
    view! {
        <div class="flex aspect-4/3 w-full items-center justify-center bg-muted p-3">
            <div class=format!(
                "aspect-2/3 h-full bg-linear-to-br from-primary/70 to-primary/25 {}",
                cover_style_class(style),
            ) />
        </div>
    }
}

#[derive(Clone, Copy)]
struct Palette {
    bg: &'static str,
    panel: &'static str,
    bar: &'static str,
    accent: &'static str,
}

const LIGHT: Palette = Palette {
    bg: "#faf8f3",
    panel: "#eee8dc",
    bar: "#d7cebe",
    accent: "#c73e2c",
};

const DARK: Palette = Palette {
    bg: "#121216",
    panel: "#09090c",
    bar: "#2a2832",
    accent: "#eb6652",
};

#[component]
fn ModePreview(mode: ThemeDarkMode) -> impl IntoView {
    match mode {
        ThemeDarkMode::Light => view! { <ModeMiniApp p=LIGHT /> }.into_any(),
        ThemeDarkMode::Dark => view! { <ModeMiniApp p=DARK /> }.into_any(),
        ThemeDarkMode::System => view! { <SystemPreview /> }.into_any(),
    }
}

#[component]
fn SystemPreview() -> impl IntoView {
    view! {
        <div class="relative aspect-4/3 w-full">
            <div class="absolute inset-0">
                <ModeMiniApp p=LIGHT />
            </div>
            <div class="absolute inset-0" style="clip-path: polygon(100% 0, 100% 100%, 0 100%)">
                <ModeMiniApp p=DARK />
            </div>
        </div>
    }
}

#[component]
fn ModeMiniApp(p: Palette) -> impl IntoView {
    view! {
        <div
            class="flex aspect-4/3 w-full gap-1.5 p-1.5"
            style=format!("background:{}", p.panel)
        >
            <div class="flex w-[30%] flex-col gap-1 pt-1">
                <div class="h-1 w-3/4 rounded-full" style=format!("background:{}", p.accent) />
                <div class="h-1 w-1/2 rounded-full" style=format!("background:{}", p.bar) />
                <div class="h-1 w-2/3 rounded-full" style=format!("background:{}", p.bar) />
            </div>
            <div
                class="grid flex-1 grid-cols-2 content-start gap-1 rounded-sm p-1.5"
                style=format!("background:{}", p.bg)
            >
                <div class="aspect-2/3 rounded-xs" style=format!("background:{}", p.bar) />
                <div class="aspect-2/3 rounded-xs" style=format!("background:{}", p.bar) />
                <div class="aspect-2/3 rounded-xs" style=format!("background:{}", p.bar) />
                <div class="aspect-2/3 rounded-xs" style=format!("background:{}", p.bar) />
            </div>
        </div>
    }
}

#[component]
fn ThemePreview(color: ColorTheme) -> impl IntoView {
    let theme = AppTheme::expect();
    view! {
        <div class=move || if theme.is_dark() { "dark" } else { "" } data-theme=color_name(color)>
            <ThemeMiniApp />
        </div>
    }
}

#[component]
fn ThemeMiniApp() -> impl IntoView {
    view! {
        <div class="flex aspect-4/3 w-full gap-1.5 bg-sidebar p-1.5">
            <div class="flex w-[32%] flex-col gap-1 pt-1">
                <div class="h-1.5 w-full rounded-sm bg-primary" />
                <div class="h-1 w-3/4 rounded-full bg-sidebar-accent-foreground/60" />
                <div class="h-1 w-2/3 rounded-full bg-muted-foreground/40" />
            </div>
            <div class="flex flex-1 flex-col gap-1 rounded-sm border border-border bg-background p-1.5">
                <div class="flex gap-1">
                    <div class="h-2 w-7 rounded-sm bg-primary" />
                    <div class="h-2 flex-1 rounded-sm bg-accent" />
                </div>
                <div class="grid grid-cols-3 gap-1">
                    <div class="aspect-2/3 rounded-xs border border-border bg-muted" />
                    <div class="aspect-2/3 rounded-xs border border-border bg-muted" />
                    <div class="aspect-2/3 rounded-xs border border-border bg-muted" />
                </div>
            </div>
        </div>
    }
}
