use std::ffi::OsString;
use std::path::{Path, PathBuf};

fn temp_path(path: &Path) -> PathBuf {
    let mut name = OsString::from(".");
    name.push(path.file_name().unwrap_or_default());
    name.push(format!(".{}.tmp", uuid::Uuid::new_v4()));
    path.with_file_name(name)
}

fn parent_dir(path: &Path) -> Option<&Path> {
    path.parent().filter(|p| !p.as_os_str().is_empty())
}

pub(crate) fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = parent_dir(path) {
        std::fs::create_dir_all(parent)?;
    }

    let tmp = temp_path(path);
    let result = std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, path));
    if result.is_err() {
        std::fs::remove_file(&tmp).ok();
    }
    result
}

pub(crate) async fn write_async(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = parent_dir(path) {
        tokio::fs::create_dir_all(parent).await?;
    }

    let tmp = temp_path(path);
    let result = match tokio::fs::write(&tmp, bytes).await {
        Ok(()) => tokio::fs::rename(&tmp, path).await,
        Err(e) => Err(e),
    };
    if result.is_err() {
        tokio::fs::remove_file(&tmp).await.ok();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_into_a_bare_relative_file_name() {
        let tmp = temp_path(Path::new("state.json"));
        assert_eq!(tmp.parent(), Some(Path::new("")));
        let name = tmp.file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            name.starts_with(".state.json.") && name.ends_with(".tmp"),
            "{name}"
        );
    }

    #[test]
    fn leaves_no_temp_file_when_the_rename_fails() {
        let dir = std::env::temp_dir().join(format!("nomanga-atomic-{}", uuid::Uuid::new_v4()));
        let target = dir.join("occupied");
        std::fs::create_dir_all(target.join("child")).unwrap();

        assert!(write(&target, b"x").is_err());

        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .filter(|n| n != "occupied")
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }
}
