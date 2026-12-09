use std::path::{Path, PathBuf};
use std::process::Command;

use nomanga_dto::window::{WindowButton, WindowControlsLayout};

const TILING_WMS: &[&str] = &[
    "hyprland",
    "sway",
    "i3",
    "niri",
    "river",
    "bspwm",
    "dwm",
    "dwl",
    "awesome",
    "xmonad",
    "qtile",
    "herbstluftwm",
    "leftwm",
    "spectrwm",
];

const GTK_DES: &[&str] = &[
    "gnome", "ubuntu", "budgie", "pantheon", "pop", "cinnamon", "mate", "zorin",
];

const KDE_DES: &[&str] = &["kde", "plasma"];

#[tauri::command]
pub async fn window_controls() -> WindowControlsLayout {
    tauri::async_runtime::spawn_blocking(detect_window_controls)
        .await
        .unwrap_or_else(|_| default_controls())
}

fn default_controls() -> WindowControlsLayout {
    WindowControlsLayout {
        left: vec![],
        right: vec![
            WindowButton::Minimize,
            WindowButton::Maximize,
            WindowButton::Close,
        ],
        native_left_inset: false,
    }
}

fn detect_window_controls() -> WindowControlsLayout {
    #[cfg(target_os = "macos")]
    {
        WindowControlsLayout {
            left: vec![],
            right: vec![],
            native_left_inset: true,
        }
    }

    #[cfg(target_os = "windows")]
    {
        default_controls()
    }

    #[cfg(target_os = "linux")]
    {
        detect_linux_controls()
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        default_controls()
    }
}

#[cfg(target_os = "linux")]
fn detect_linux_controls() -> WindowControlsLayout {
    let hyprland_sig = env_var_opt("HYPRLAND_INSTANCE_SIGNATURE");
    let swaysock = env_var_opt("SWAYSOCK");
    let i3sock = env_var_opt("I3SOCK");
    let niri_socket = env_var_opt("NIRI_SOCKET");
    let xdg_current_desktop = env_var_opt("XDG_CURRENT_DESKTOP");
    let xdg_session_desktop = env_var_opt("XDG_SESSION_DESKTOP");
    let desktop_session = env_var_opt("DESKTOP_SESSION");

    detect_linux_controls_with(
        hyprland_sig.as_deref(),
        swaysock.as_deref(),
        i3sock.as_deref(),
        niri_socket.as_deref(),
        xdg_current_desktop.as_deref(),
        xdg_session_desktop.as_deref(),
        desktop_session.as_deref(),
        read_kwinrc_file,
        run_gsettings_button_layout,
    )
}

#[cfg(target_os = "linux")]
fn env_var_opt(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|val| val.trim().to_owned())
        .filter(|val| !val.is_empty())
}

#[allow(clippy::too_many_arguments)]
fn detect_linux_controls_with<FKde, FGtk>(
    hyprland_sig: Option<&str>,
    swaysock: Option<&str>,
    i3sock: Option<&str>,
    niri_socket: Option<&str>,
    xdg_current_desktop: Option<&str>,
    xdg_session_desktop: Option<&str>,
    desktop_session: Option<&str>,
    read_kwinrc: FKde,
    read_gsettings: FGtk,
) -> WindowControlsLayout
where
    FKde: FnOnce() -> Option<String>,
    FGtk: FnOnce() -> Option<String>,
{
    if is_tiling_wm_from(
        hyprland_sig,
        swaysock,
        i3sock,
        niri_socket,
        xdg_current_desktop,
        xdg_session_desktop,
        desktop_session,
    ) {
        return WindowControlsLayout {
            left: vec![],
            right: vec![],
            native_left_inset: false,
        };
    }

    let tokens = desktop_tokens(xdg_current_desktop, xdg_session_desktop, desktop_session);

    if tokens.iter().any(|token| KDE_DES.contains(&token.as_str())) {
        return read_kwinrc()
            .as_deref()
            .map(parse_kwinrc_buttons)
            .unwrap_or_else(default_controls);
    }

    if tokens.iter().any(|token| GTK_DES.contains(&token.as_str())) {
        return read_gsettings()
            .as_deref()
            .and_then(parse_gtk_button_layout)
            .unwrap_or_else(default_controls);
    }

    default_controls()
}

fn non_empty(value: Option<&str>) -> bool {
    value.is_some_and(|s| !s.trim().is_empty())
}

fn desktop_tokens(
    xdg_current_desktop: Option<&str>,
    xdg_session_desktop: Option<&str>,
    desktop_session: Option<&str>,
) -> Vec<String> {
    [xdg_current_desktop, xdg_session_desktop, desktop_session]
        .into_iter()
        .flatten()
        .flat_map(|raw| {
            raw.split(|c: char| c == ':' || c == '-' || c == '_' || c.is_whitespace())
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .map(str::to_ascii_lowercase)
        })
        .collect()
}

fn is_tiling_wm_from(
    hyprland_sig: Option<&str>,
    swaysock: Option<&str>,
    i3sock: Option<&str>,
    niri_socket: Option<&str>,
    xdg_current_desktop: Option<&str>,
    xdg_session_desktop: Option<&str>,
    desktop_session: Option<&str>,
) -> bool {
    if non_empty(hyprland_sig) || non_empty(swaysock) || non_empty(i3sock) || non_empty(niri_socket)
    {
        return true;
    }

    desktop_tokens(xdg_current_desktop, xdg_session_desktop, desktop_session)
        .iter()
        .any(|token| TILING_WMS.contains(&token.as_str()))
}

fn parse_gtk_side(side: &str) -> Vec<WindowButton> {
    side.split(',')
        .filter_map(|item| {
            let clean = item
                .trim()
                .trim_matches(|c| c == '\'' || c == '"')
                .to_ascii_lowercase();
            match clean.as_str() {
                "minimize" => Some(WindowButton::Minimize),
                "maximize" => Some(WindowButton::Maximize),
                "close" => Some(WindowButton::Close),
                _ => None,
            }
        })
        .collect()
}

pub(crate) fn parse_gtk_button_layout(raw: &str) -> Option<WindowControlsLayout> {
    let trimmed = raw.trim().trim_matches(|c| c == '\'' || c == '"').trim();
    let (left_raw, right_raw) = trimmed.split_once(':')?;
    Some(WindowControlsLayout {
        left: parse_gtk_side(left_raw),
        right: parse_gtk_side(right_raw),
        native_left_inset: false,
    })
}

fn parse_kde_codes(raw: &str) -> Vec<WindowButton> {
    raw.trim()
        .chars()
        .filter_map(|code| match code.to_ascii_uppercase() {
            'I' => Some(WindowButton::Minimize),
            'A' => Some(WindowButton::Maximize),
            'X' => Some(WindowButton::Close),
            _ => None,
        })
        .collect()
}

pub(crate) fn parse_kwinrc_buttons(contents: &str) -> WindowControlsLayout {
    let mut in_section = false;
    let mut left = Vec::new();
    let mut right = Vec::new();
    let mut saw_right = false;

    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_section = line == "[org.kde.kdecoration2]";
            continue;
        }
        if !in_section {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "ButtonsOnLeft" => {
                left = parse_kde_codes(value);
            }
            "ButtonsOnRight" => {
                saw_right = true;
                right = parse_kde_codes(value);
            }
            _ => {}
        }
    }

    if !saw_right {
        right = vec![
            WindowButton::Minimize,
            WindowButton::Maximize,
            WindowButton::Close,
        ];
    }

    WindowControlsLayout {
        left,
        right,
        native_left_inset: false,
    }
}

#[cfg(target_os = "linux")]
fn kwinrc_path() -> Option<PathBuf> {
    if let Some(config_home) = env_var_opt("XDG_CONFIG_HOME") {
        return Some(Path::new(&config_home).join("kwinrc"));
    }
    env_var_opt("HOME").map(|home| Path::new(&home).join(".config").join("kwinrc"))
}

#[cfg(target_os = "linux")]
fn read_kwinrc_file() -> Option<String> {
    let path = kwinrc_path()?;
    std::fs::read_to_string(path).ok()
}

#[cfg(target_os = "linux")]
fn run_gsettings_button_layout() -> Option<String> {
    let output = Command::new("gsettings")
        .args(["get", "org.gnome.desktop.wm.preferences", "button-layout"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiling_wm_detection_matches_env_sockets_and_desktops() {
        assert!(is_tiling_wm_from(
            Some("abc"),
            None,
            None,
            None,
            None,
            None,
            None
        ));
        assert!(is_tiling_wm_from(
            None,
            Some("/tmp/sway.sock"),
            None,
            None,
            None,
            None,
            None
        ));
        assert!(is_tiling_wm_from(
            None,
            None,
            Some("/tmp/i3.sock"),
            None,
            None,
            None,
            None
        ));
        assert!(is_tiling_wm_from(
            None,
            None,
            None,
            Some("/run/user/1000/niri.sock"),
            None,
            None,
            None
        ));
        assert!(is_tiling_wm_from(
            None,
            None,
            None,
            None,
            Some("Hyprland"),
            None,
            Some("hyprland-uwsm")
        ));
        assert!(is_tiling_wm_from(
            None,
            None,
            None,
            None,
            None,
            None,
            Some("hyprland-uwsm")
        ));
        assert!(is_tiling_wm_from(
            None,
            None,
            None,
            None,
            Some("sway:wlroots"),
            None,
            None
        ));
        assert!(!is_tiling_wm_from(
            Some("  "),
            None,
            None,
            None,
            Some("ubuntu:GNOME"),
            Some("ubuntu"),
            Some("ubuntu")
        ));
        assert!(!is_tiling_wm_from(
            None,
            None,
            None,
            None,
            Some("KDE"),
            Some("plasma"),
            Some("plasma")
        ));
        assert!(!is_tiling_wm_from(
            None,
            None,
            None,
            None,
            Some("XFCE"),
            Some("xfce"),
            Some("xfce")
        ));
    }

    #[test]
    fn parses_gtk_button_layouts() {
        assert_eq!(
            parse_gtk_button_layout("':close'\n"),
            Some(WindowControlsLayout {
                left: vec![],
                right: vec![WindowButton::Close],
                native_left_inset: false,
            })
        );
        assert_eq!(
            parse_gtk_button_layout("'close,minimize,maximize:'"),
            Some(WindowControlsLayout {
                left: vec![
                    WindowButton::Close,
                    WindowButton::Minimize,
                    WindowButton::Maximize,
                ],
                right: vec![],
                native_left_inset: false,
            })
        );
        assert_eq!(
            parse_gtk_button_layout("'appmenu:minimize,maximize,close'"),
            Some(WindowControlsLayout {
                left: vec![],
                right: vec![
                    WindowButton::Minimize,
                    WindowButton::Maximize,
                    WindowButton::Close,
                ],
                native_left_inset: false,
            })
        );
        assert_eq!(parse_gtk_button_layout("close"), None);
    }

    #[test]
    fn parses_kwinrc_buttons_and_defaults() {
        let custom = "
[Windows]
MaximizeButtonLeftClickCommand=Maximize

[org.kde.kdecoration2]
ButtonsOnLeft=XMF
ButtonsOnRight=IA

[Other]
ButtonsOnRight=X
";
        assert_eq!(
            parse_kwinrc_buttons(custom),
            WindowControlsLayout {
                left: vec![WindowButton::Close],
                right: vec![WindowButton::Minimize, WindowButton::Maximize],
                native_left_inset: false,
            }
        );

        let missing_right = "
[org.kde.kdecoration2]
ButtonsOnLeft=M
";
        assert_eq!(
            parse_kwinrc_buttons(missing_right),
            WindowControlsLayout {
                left: vec![],
                right: vec![
                    WindowButton::Minimize,
                    WindowButton::Maximize,
                    WindowButton::Close,
                ],
                native_left_inset: false,
            }
        );

        let explicit_empty_right = "
[org.kde.kdecoration2]
ButtonsOnLeft=XAI
ButtonsOnRight=
";
        assert_eq!(
            parse_kwinrc_buttons(explicit_empty_right),
            WindowControlsLayout {
                left: vec![
                    WindowButton::Close,
                    WindowButton::Maximize,
                    WindowButton::Minimize,
                ],
                right: vec![],
                native_left_inset: false,
            }
        );
    }

    #[test]
    fn detect_linux_controls_dispatches_by_desktop() {
        let hypr = detect_linux_controls_with(
            Some("sig"),
            None,
            None,
            None,
            Some("Hyprland"),
            None,
            Some("hyprland-uwsm"),
            || panic!("kwinrc should not be read on hyprland"),
            || panic!("gsettings should not run on hyprland"),
        );
        assert_eq!(hypr, WindowControlsLayout::default());

        let gnome = detect_linux_controls_with(
            None,
            None,
            None,
            None,
            Some("GNOME"),
            None,
            None,
            || panic!("kwinrc should not be read on gnome"),
            || Some("':close'\n".to_owned()),
        );
        assert_eq!(
            gnome,
            WindowControlsLayout {
                left: vec![],
                right: vec![WindowButton::Close],
                native_left_inset: false,
            }
        );

        let kde = detect_linux_controls_with(
            None,
            None,
            None,
            None,
            Some("KDE"),
            Some("plasma"),
            None,
            || Some("[org.kde.kdecoration2]\nButtonsOnLeft=X\nButtonsOnRight=IA\n".to_owned()),
            || panic!("gsettings should not run on kde"),
        );
        assert_eq!(
            kde,
            WindowControlsLayout {
                left: vec![WindowButton::Close],
                right: vec![WindowButton::Minimize, WindowButton::Maximize],
                native_left_inset: false,
            }
        );

        let xfce = detect_linux_controls_with(
            None,
            None,
            None,
            None,
            Some("XFCE"),
            None,
            None,
            || panic!("kwinrc should not be read on xfce"),
            || panic!("gsettings should not run on xfce"),
        );
        assert_eq!(xfce, default_controls());
    }
}
