use serde::{Deserialize, Serialize};

// Corner rounding in `rem`, written straight into the `--radius` custom
// property that every other radius in the stylesheet is derived from. The
// default is the value the app shipped with before the setting existed, so an
// install that never touches the slider looks exactly as it did.
pub const RADIUS_MIN: f32 = 0.0;
pub const RADIUS_MAX: f32 = 1.5;
pub const RADIUS_STEP: f32 = 0.05;
pub const RADIUS_DEFAULT: f32 = 0.625;

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    #[default]
    Default,
    Void,
    Havoc,
    Amber,
    Rose,
    Cyberpunk,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeDarkMode {
    #[default]
    System,
    Light,
    Dark,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoverStyle {
    #[default]
    Default,
    Rounded,
    Border,
    Shadow,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardSize {
    Small,
    #[default]
    Medium,
    Large,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LibraryLayout {
    #[default]
    Grid,
    List,
}

#[cfg_attr(feature = "typescript", derive(specta::Type))]
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearanceSettings {
    pub theme: Theme,
    pub dark_mode: ThemeDarkMode,
    pub show_titles: bool,
    pub compact_mode: bool,
    pub cover_style: CoverStyle,
    pub card_size: CardSize,
    pub library_layout: LibraryLayout,
    pub show_unread_badge: bool,
    pub radius: f32,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: Theme::Default,
            dark_mode: ThemeDarkMode::System,
            show_titles: true,
            compact_mode: false,
            cover_style: CoverStyle::Default,
            card_size: CardSize::Medium,
            library_layout: LibraryLayout::Grid,
            show_unread_badge: true,
            radius: RADIUS_DEFAULT,
        }
    }
}

impl AppearanceSettings {
    // The settings file is editable by hand and the radius is the only free
    // number in it, so a NaN or a wild value would otherwise reach the
    // stylesheet verbatim -- the same distrust `source_order` gets.
    pub fn sanitize(&mut self) {
        if !self.radius.is_finite() {
            self.radius = RADIUS_DEFAULT;
            return;
        }

        self.radius = self.radius.clamp(RADIUS_MIN, RADIUS_MAX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn radius_is_clamped_to_the_slider_range() {
        let mut settings = AppearanceSettings {
            radius: 9.0,
            ..Default::default()
        };
        settings.sanitize();
        assert_eq!(settings.radius, RADIUS_MAX);

        settings.radius = -1.0;
        settings.sanitize();
        assert_eq!(settings.radius, RADIUS_MIN);
    }

    #[test]
    fn a_non_finite_radius_falls_back_to_the_default() {
        let mut settings = AppearanceSettings {
            radius: f32::NAN,
            ..Default::default()
        };
        settings.sanitize();

        assert_eq!(settings.radius, RADIUS_DEFAULT);
    }

    #[test]
    fn a_settings_file_written_before_the_setting_existed_keeps_the_old_look() {
        let settings: Settings = serde_json::from_str("{}").expect("empty settings");

        assert_eq!(settings.appearance.radius, RADIUS_DEFAULT);
    }
}
