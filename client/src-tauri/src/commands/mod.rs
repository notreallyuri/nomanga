pub mod backup;
pub mod cache;
pub mod challenge;
pub mod debug;
pub mod downloads;
pub mod extension;
pub mod history;
pub mod library;
pub mod repository;
pub mod self_update;
pub mod settings;
pub mod source;
pub mod startup;
pub mod sync;
pub mod window;

pub use nomanga_dto::library::LibraryRefreshProgress;

pub const LIBRARY_REFRESH_PROGRESS: &str = "library-refresh-progress";

use crate::error::{CommandError, CommandResult};
use crate::AppState;
use nomanga_host::error::HostResult;
use nomanga_host::registry::{Registry, SourceHandle};

pub(crate) async fn run_blocking<T, F>(f: F) -> CommandResult<T>
where
    T: Send + 'static,
    F: FnOnce() -> HostResult<T> + Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| CommandError::Internal {
            message: format!("task panicked: {e}"),
        })?
        .map_err(CommandError::from)
}

pub(crate) fn handles_in(registry: &Registry, extension_id: Option<&str>) -> Vec<SourceHandle> {
    registry
        .sources()
        .iter()
        .filter_map(|info| registry.source(&info.id).ok())
        .filter(|handle| extension_id.is_none_or(|id| handle.extension_id == id))
        .collect()
}

pub(crate) async fn refresh_sources_from_db(state: &AppState) -> CommandResult<()> {
    let enabled = nomanga_services::source::preference::enabled_ids(&state.pool).await?;
    let mut configs = nomanga_services::source::config::all_configs(&state.pool).await?;
    let handles = handles_in(&*state.registry.read()?, None);

    run_blocking(move || {
        for handle in handles {
            handle.set_config(configs.remove(&handle.info.id).unwrap_or_default())?;
            handle.set_enabled(enabled.contains(&handle.info.id))?;
        }
        Ok(())
    })
    .await
}
