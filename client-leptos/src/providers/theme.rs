use leptos::prelude::*;
use nomanga_dto::settings::appearance::{Theme as ColorTheme, ThemeDarkMode};

use crate::services::settings::SettingsStore;

pub const COLOR_THEMES: [ColorTheme; 6] = [
    ColorTheme::Default,
    ColorTheme::Havoc,
    ColorTheme::Void,
    ColorTheme::Amber,
    ColorTheme::Rose,
    ColorTheme::Cyberpunk,
];

pub const DARK_MODES: [ThemeDarkMode; 3] = [
    ThemeDarkMode::System,
    ThemeDarkMode::Light,
    ThemeDarkMode::Dark,
];

pub fn color_name(theme: ColorTheme) -> &'static str {
    match theme {
        ColorTheme::Default => "default",
        ColorTheme::Havoc => "havoc",
        ColorTheme::Void => "void",
        ColorTheme::Amber => "amber",
        ColorTheme::Rose => "rose",
        ColorTheme::Cyberpunk => "cyberpunk",
    }
}

pub fn color_label(theme: ColorTheme) -> &'static str {
    match theme {
        ColorTheme::Default => "Default",
        ColorTheme::Havoc => "Havoc",
        ColorTheme::Void => "Void",
        ColorTheme::Amber => "Amber",
        ColorTheme::Rose => "Rose",
        ColorTheme::Cyberpunk => "Cyberpunk",
    }
}

pub fn mode_name(mode: ThemeDarkMode) -> &'static str {
    match mode {
        ThemeDarkMode::System => "system",
        ThemeDarkMode::Light => "light",
        ThemeDarkMode::Dark => "dark",
    }
}

pub fn mode_label(mode: ThemeDarkMode) -> &'static str {
    match mode {
        ThemeDarkMode::System => "System",
        ThemeDarkMode::Light => "Light",
        ThemeDarkMode::Dark => "Dark",
    }
}

/// Renders a radius the way the settings row shows it: no trailing zeros, so
/// the shipped 0.625 reads as itself rather than as a rounded 0.63.
pub fn trim(radius: f32) -> String {
    let text = format!("{radius:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');

    if text.is_empty() {
        "0".to_owned()
    } else {
        text.to_owned()
    }
}

#[derive(Clone, Copy)]
pub struct AppTheme {
    store: SettingsStore,
    inner: nocomponents::utils::theme::ThemeContext,
}

impl AppTheme {
    /// Drives the `nocomponents` provider from stored settings. That provider owns the
    /// `dark` class, the `data-theme` attribute and the inline `--radius` on `<html>`;
    /// this only decides what they say. Writing any of them directly would be undone the
    /// next time the provider's own effect ran.
    pub fn provide(store: SettingsStore) -> Self {
        let inner = nocomponents::utils::theme::use_theme();
        let appearance = store.appearance();

        Effect::new(move |_| {
            let appearance = appearance.get();

            inner.current.set(match appearance.dark_mode {
                ThemeDarkMode::System => nocomponents::utils::theme::Theme::System,
                ThemeDarkMode::Light => nocomponents::utils::theme::Theme::Light,
                ThemeDarkMode::Dark => nocomponents::utils::theme::Theme::Dark,
            });

            inner.set_color(color_name(appearance.theme));

            // Every other radius in the stylesheet is a multiple of this one, so
            // the single length re-rounds the whole app at once.
            inner.set_radius(format!("{}rem", trim(appearance.radius)));
        });

        let theme = Self { store, inner };
        provide_context(theme);
        theme
    }

    pub fn expect() -> Self {
        expect_context::<Self>()
    }

    pub fn mode(&self) -> Signal<ThemeDarkMode> {
        let appearance = self.store.appearance();
        Signal::derive(move || appearance.get().dark_mode)
    }

    pub fn color(&self) -> Signal<ColorTheme> {
        let appearance = self.store.appearance();
        Signal::derive(move || appearance.get().theme)
    }

    pub fn set_mode(&self, mode: ThemeDarkMode) {
        self.store.update(|s| s.appearance.dark_mode = mode);
    }

    pub fn set_color(&self, theme: ColorTheme) {
        self.store.update(|s| s.appearance.theme = theme);
    }

    /// Which of the two the mode actually resolved to — `System` asks the OS.
    pub fn is_dark(&self) -> bool {
        self.inner.is_dark()
    }
}
