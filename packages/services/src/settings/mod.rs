use crate::error::ServiceResult;
use std::path::Path;

pub mod reader;

pub use nomanga_dto::settings::{Settings, appearance, browse, sidebar, system};

pub fn load(path: &Path) -> ServiceResult<Settings> {
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let mut settings: Settings = serde_json::from_str(&text)?;
            sanitize(&mut settings);
            Ok(settings)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
        Err(e) => Err(e.into()),
    }
}

pub fn save(path: &Path, settings: &Settings) -> ServiceResult<Settings> {
    // Sanitised on the way in as well as on the way out: the frontend is the
    // one place a radius outside the slider's range can come from, and a file
    // written with one would be corrected only on the next load.
    let mut settings = settings.clone();
    sanitize(&mut settings);

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let json = serde_json::to_string_pretty(&settings)?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "settings.json".to_owned());
    let tmp = path.with_file_name(format!(".{file_name}.{}.tmp", uuid::Uuid::new_v4()));

    let written = std::fs::write(&tmp, json).and_then(|()| std::fs::rename(&tmp, path));
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }

    Ok(settings)
}

fn sanitize(settings: &mut Settings) {
    settings.sidebar.pinned_sources = settings.sidebar.pinned();
    settings.browse.source_order = settings.browse.order();
    settings.appearance.sanitize();
    settings.system.sanitize();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("nomanga-settings-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn save_returns_and_writes_sanitized_settings() {
        let dir = temp_dir();
        let path = dir.join("settings.json");

        let mut settings = Settings::default();
        settings.sidebar.pinned_sources = ["a", "a", "b", "c", "d", "e", "f"]
            .into_iter()
            .map(String::from)
            .collect();
        settings.browse.source_order = ["x", "y", "x"].into_iter().map(String::from).collect();
        settings.appearance.radius = 99.0;

        let saved = save(&path, &settings).unwrap();
        assert_eq!(saved.sidebar.pinned_sources, ["a", "b", "c", "d", "e"]);
        assert_eq!(saved.browse.source_order, ["x", "y"]);
        assert_eq!(saved.appearance.radius, appearance::RADIUS_MAX);

        let loaded = load(&path).unwrap();
        assert_eq!(loaded.sidebar.pinned_sources, saved.sidebar.pinned_sources);
        assert_eq!(loaded.browse.source_order, saved.browse.source_order);
        assert_eq!(loaded.appearance.radius, saved.appearance.radius);

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn concurrent_saves_all_succeed_and_leave_no_temp_files() {
        let dir = temp_dir();
        let path = dir.join("settings.json");

        let handles: Vec<_> = (0..16)
            .map(|i| {
                let path = path.clone();
                std::thread::spawn(move || {
                    let mut settings = Settings::default();
                    settings.browse.source_order = vec![format!("source-{i}")];
                    for _ in 0..10 {
                        save(&path, &settings).unwrap();
                    }
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }

        let loaded = load(&path).unwrap();
        assert_eq!(loaded.browse.source_order.len(), 1);
        assert!(loaded.browse.source_order[0].starts_with("source-"));

        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .filter(|n| n != "settings.json")
            .collect();
        assert!(leftovers.is_empty(), "temp files left behind: {leftovers:?}");

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
