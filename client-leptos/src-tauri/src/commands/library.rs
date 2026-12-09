use crate::{
    commands::LibraryRefreshProgress, error::CommandError, error::CommandResult, AppState,
};
use nomanga_core::data::manga::{Manga, MangaSimple};
use nomanga_core::extension::query::MangaRef;
use nomanga_core::extension::rate_limit::SourceMethod;
use nomanga_host::registry::Registry;
use nomanga_services::library::{
    self, Category, CategoryCount, CategoryFilter, CategoryOptions, EntryRef, LibraryItem,
    LibrarySearch, LibraryUpdate, RefreshScope,
};
use sqlx::SqlitePool;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use tauri::State;
pub use nomanga_dto::library::{RefreshFailure, RefreshSummary};



#[tauri::command]
pub async fn refresh_library(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
    scope: RefreshScope,
    force: bool,
) -> CommandResult<RefreshSummary> {
    let Ok(_guard) = state.refresh_lock.try_lock() else {
        return Err(CommandError::Internal {
            message: "a library refresh is already in progress".to_owned(),
        });
    };

    run_refresh(
        &state.pool,
        &state.registry,
        &app,
        scope,
        force,
        &state.refresh_cancel,
        &_guard,
    )
    .await
}

#[tauri::command]
pub async fn cancel_library_refresh(state: State<'_, AppState>) -> CommandResult<()> {
    state.refresh_cancel.store(true, Ordering::Relaxed);

    Ok(())
}

pub async fn run_refresh(
    pool: &SqlitePool,
    registry: &Arc<RwLock<Registry>>,
    app: &tauri::AppHandle,
    scope: RefreshScope,
    force: bool,
    cancel: &Arc<AtomicBool>,
    // Proof the caller holds `AppState::refresh_lock`: the cancel flag and the
    // progress events are shared, so two runs must never overlap.
    _guard: &tokio::sync::MutexGuard<'_, ()>,
) -> CommandResult<RefreshSummary> {
    // Cleared here rather than after the loop so a cancel raised once the
    // previous run had already ended cannot carry into this one.
    cancel.store(false, Ordering::Relaxed);

    let targets = library::entries_to_refresh(pool, &scope, force).await?;
    let total = targets.len() as u32;

    // Terminal event however the run ends. Listeners treat `done == total` as
    // "the run is over" and clear their progress on it, so a cancelled or
    // failed run has to send one too or the UI would sit on a bar that never
    // finishes. What actually happened is carried by the summary, not by the
    // counts.
    struct ProgressFinishGuard {
        app: tauri::AppHandle,
        total: u32,
    }

    impl Drop for ProgressFinishGuard {
        fn drop(&mut self) {
            let payload = LibraryRefreshProgress {
                done: self.total,
                total: self.total,
                current_title: String::new(),
            };
            tauri::Emitter::emit(
                &self.app,
                crate::commands::LIBRARY_REFRESH_PROGRESS,
                &payload,
            )
            .ok();
        }
    }

    let _finish = ProgressFinishGuard {
        app: app.clone(),
        total,
    };

    let mut checked = 0u32;
    let mut new_chapters = 0u32;
    let mut cancelled = false;
    let mut failed: Vec<RefreshFailure> = Vec::new();

    for (index, target) in targets.iter().enumerate() {
        // Checked before the fetch rather than after, so cancelling does not
        // still pay for one more round trip to a source.
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }

        let payload = LibraryRefreshProgress {
            done: index as u32,
            total,
            current_title: target.title.clone(),
        };
        tauri::Emitter::emit(app, crate::commands::LIBRARY_REFRESH_PROGRESS, &payload).ok();

        // A source that will not resolve -- an extension uninstalled since the
        // entry was saved, or one that failed to compile this session -- is this
        // entry's problem, not the run's. Propagating here aborted the whole
        // check on the first such entry and left everything after it unchecked.
        let handle = {
            let registry = registry.read()?;
            match registry.source(&target.source_id) {
                Ok(handle) => handle,
                Err(error) => {
                    failed.push(RefreshFailure {
                        source_id: target.source_id.clone(),
                        manga_id: target.manga_id.clone(),
                        title: target.title.clone(),
                        error: error.to_string(),
                    });
                    continue;
                }
            }
        };

        let manga_id = target.manga_id.clone();
        let source_id = target.source_id.clone();
        let fetched = tokio::task::spawn_blocking(move || {
            handle.throttled(SourceMethod::Chapters, |ext| {
                ext.chapters(&source_id, MangaRef { manga_id })
            })
        })
        .await
        .map_err(|e| CommandError::Internal {
            message: format!("task panicked: {e}"),
        })?;

        // A single flaky source shouldn't abort the whole run, but it should not
        // vanish either: the error is carried out in the summary so the caller
        // can say which entries went unchecked and why.
        match fetched {
            Ok(chapters) => {
                new_chapters +=
                    library::sync_chapters(pool, &target.source_id, &target.manga_id, &chapters)
                        .await?;
                checked += 1;

                // Only a real check counts as one. Stamping a failure here would
                // put the entry under the throttle in `entries_to_refresh`, so a
                // source that was briefly down would be skipped for hours and
                // its series would look up to date when nothing had read them.
                library::mark_checked(pool, &target.source_id, &target.manga_id).await?;
            }
            Err(error) => failed.push(RefreshFailure {
                source_id: target.source_id.clone(),
                manga_id: target.manga_id.clone(),
                title: target.title.clone(),
                error: error.to_string(),
            }),
        }
    }

    Ok(RefreshSummary {
        checked,
        new_chapters,
        cancelled,
        failed,
    })
}

#[tauri::command]
pub async fn library_updates(
    state: State<'_, AppState>,
    limit: u32,
) -> CommandResult<Vec<LibraryUpdate>> {
    let res = library::library_updates(&state.pool, limit as i64).await?;

    Ok(res)
}

#[tauri::command]
pub async fn clear_library_updates(state: State<'_, AppState>) -> CommandResult<()> {
    library::clear_updates(&state.pool).await?;

    Ok(())
}

#[tauri::command]
pub async fn list_library(
    state: State<'_, AppState>,
    filter: CategoryFilter,
    search: Option<LibrarySearch>,
) -> CommandResult<Vec<LibraryItem>> {
    let res = library::list_library(&state.pool, &filter, search.as_ref()).await?;

    Ok(res)
}

#[tauri::command]
pub async fn add_to_library(
    state: State<'_, AppState>,
    source_id: String,
    manga_id: String,
    total_chapters: Option<i32>,
) -> CommandResult<()> {
    library::add_to_library(&state.pool, &source_id, &manga_id, total_chapters).await?;

    Ok(())
}

#[tauri::command]
pub async fn add_listing_to_library(
    state: State<'_, AppState>,
    source_id: String,
    item: MangaSimple,
) -> CommandResult<()> {
    library::add_listing_to_library(&state.pool, &source_id, &item).await?;

    Ok(())
}

#[tauri::command]
pub async fn add_manga_to_library(
    state: State<'_, AppState>,
    source_id: String,
    manga: Manga,
    total_chapters: Option<i32>,
) -> CommandResult<()> {
    library::add_manga_to_library(&state.pool, &source_id, &manga, total_chapters).await?;

    Ok(())
}

#[tauri::command]
pub async fn cache_entry_chapters(
    state: State<'_, AppState>,
    source_id: String,
    manga_id: String,
) -> CommandResult<u32> {
    let handle = {
        let registry = state.registry.read()?;
        registry.source(&source_id)?
    };

    let called_id = source_id.clone();
    let fetch_id = source_id.clone();
    let fetch_manga_id = manga_id.clone();

    let chapters = tokio::task::spawn_blocking(move || {
        handle.throttled(SourceMethod::Chapters, |ext| {
            ext.chapters(
                &fetch_id,
                MangaRef {
                    manga_id: fetch_manga_id.clone(),
                },
            )
        })
    })
    .await
    .map_err(|e| CommandError::Internal {
        message: format!("task panicked: {e}"),
    })?
    .map_err(|e| CommandError::from(e).with_source_id(&called_id))?;

    let added = library::sync_chapters(&state.pool, &source_id, &manga_id, &chapters).await?;

    Ok(added)
}

#[tauri::command]
pub async fn remove_from_library(
    state: State<'_, AppState>,
    source_id: String,
    manga_id: String,
) -> CommandResult<()> {
    library::remove_from_library(&state.pool, &source_id, &manga_id).await?;

    Ok(())
}

#[tauri::command]
pub async fn is_in_library(
    state: State<'_, AppState>,
    source_id: String,
    manga_id: String,
) -> CommandResult<bool> {
    let res = library::is_in_library(&state.pool, &source_id, &manga_id).await?;

    Ok(res)
}

#[tauri::command]
pub async fn list_categories(state: State<'_, AppState>) -> CommandResult<Vec<Category>> {
    let res = library::list_categories(&state.pool).await?;

    Ok(res)
}

#[tauri::command]
pub async fn library_lock_is_set(state: State<'_, AppState>) -> CommandResult<bool> {
    let res = library::lock::has_password(&state.pool).await?;

    Ok(res)
}

#[tauri::command]
pub async fn verify_library_password(
    state: State<'_, AppState>,
    password: String,
) -> CommandResult<bool> {
    let res = library::lock::verify_password(&state.pool, &password).await?;

    Ok(res)
}

#[tauri::command]
pub async fn set_library_password(
    state: State<'_, AppState>,
    current: Option<String>,
    password: String,
) -> CommandResult<()> {
    library::lock::set_password(&state.pool, current.as_deref(), &password).await?;

    Ok(())
}

#[tauri::command]
pub async fn clear_library_lock(state: State<'_, AppState>) -> CommandResult<()> {
    library::lock::clear_password(&state.pool).await?;

    Ok(())
}

#[tauri::command]
pub async fn create_category(state: State<'_, AppState>, name: String) -> CommandResult<Category> {
    let res = library::create_category(&state.pool, &name).await?;

    Ok(res)
}

#[tauri::command]
pub async fn rename_category(
    state: State<'_, AppState>,
    category_id: String,
    name: String,
) -> CommandResult<()> {
    library::rename_category(&state.pool, &category_id, &name).await?;

    Ok(())
}

#[tauri::command]
pub async fn update_category_options(
    state: State<'_, AppState>,
    category_id: String,
    options: CategoryOptions,
) -> CommandResult<()> {
    library::update_category_options(&state.pool, &category_id, &options).await?;

    Ok(())
}

#[tauri::command]
pub async fn delete_category(state: State<'_, AppState>, category_id: String) -> CommandResult<()> {
    library::delete_category(&state.pool, &category_id).await?;

    Ok(())
}

#[tauri::command]
pub async fn reorder_categories(
    state: State<'_, AppState>,
    category_ids: Vec<String>,
) -> CommandResult<()> {
    let refs: Vec<&str> = category_ids.iter().map(String::as_str).collect();

    library::reorder_categories(&state.pool, &refs).await?;

    Ok(())
}

#[tauri::command]
pub async fn categories_for_entry(
    state: State<'_, AppState>,
    source_id: String,
    manga_id: String,
) -> CommandResult<Vec<String>> {
    let res = library::categories_for_entry(&state.pool, &source_id, &manga_id).await?;

    Ok(res)
}

#[tauri::command]
pub async fn bulk_category_counts(
    state: State<'_, AppState>,
    entries: Vec<EntryRef>,
) -> CommandResult<Vec<CategoryCount>> {
    let res = library::category_counts_for_entries(&state.pool, &entries).await?;

    Ok(res)
}

#[tauri::command]
pub async fn bulk_update_categories(
    state: State<'_, AppState>,
    entries: Vec<EntryRef>,
    add: Vec<String>,
    remove: Vec<String>,
) -> CommandResult<()> {
    let add_refs: Vec<&str> = add.iter().map(String::as_str).collect();
    let remove_refs: Vec<&str> = remove.iter().map(String::as_str).collect();

    library::bulk_update_categories(&state.pool, &entries, &add_refs, &remove_refs).await?;

    Ok(())
}

#[tauri::command]
pub async fn set_entry_categories(
    state: State<'_, AppState>,
    source_id: String,
    manga_id: String,
    category_ids: Vec<String>,
) -> CommandResult<()> {
    let refs: Vec<&str> = category_ids.iter().map(String::as_str).collect();

    library::set_entry_categories(&state.pool, &source_id, &manga_id, &refs).await?;

    Ok(())
}
