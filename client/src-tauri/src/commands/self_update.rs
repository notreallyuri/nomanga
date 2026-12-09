use nomanga_dto::self_update::SelfUpdateInfo;
use tauri::AppHandle;

use crate::error::{CommandError, CommandResult};

#[cfg(any(target_os = "windows", target_os = "macos"))]
#[derive(Default)]
pub struct PendingUpdate(pub tokio::sync::Mutex<Option<tauri_plugin_updater::Update>>);

#[tauri::command]
pub fn self_update_supported() -> bool {
    cfg!(any(windows, target_os = "macos"))
}

#[tauri::command]
pub fn app_version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
pub async fn check_self_update(app: AppHandle) -> CommandResult<Option<SelfUpdateInfo>> {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        use tauri::Manager;
        use tauri_plugin_updater::UpdaterExt;

        let updater = app.updater().map_err(internal)?;
        let found = updater.check().await.map_err(internal)?;

        let pending = app.state::<PendingUpdate>();
        let mut slot = pending.0.lock().await;

        Ok(match found {
            Some(update) => {
                let info = SelfUpdateInfo {
                    version: update.version.clone(),
                    current_version: update.current_version.clone(),
                    notes: update.body.clone(),
                };
                *slot = Some(update);
                Some(info)
            }
            None => {
                *slot = None;
                None
            }
        })
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = app;
        Ok(None)
    }
}

#[tauri::command]
pub async fn install_self_update(app: AppHandle) -> CommandResult<()> {
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    {
        use tauri::Manager;

        let pending = app.state::<PendingUpdate>();
        let slot = pending.0.lock().await;
        let update = slot.as_ref().ok_or_else(|| CommandError::Internal {
            message: "no update is waiting to be installed".into(),
        })?;

        update
            .download_and_install(|_, _| {}, || {})
            .await
            .map_err(internal)?;

        drop(slot);
        app.restart()
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = app;
        Err(CommandError::Internal {
            message: "app updates are not supported on this platform".into(),
        })
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn internal(err: tauri_plugin_updater::Error) -> CommandError {
    CommandError::Internal {
        message: err.to_string(),
    }
}
