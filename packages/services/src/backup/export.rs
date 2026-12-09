use super::rows::{
    CategoryRow, EntryCategoryRow, LibraryEntryRow, MangaRow, ProgressRow, ReadChapterRow,
    ReaderOverrideRow, RepositoryRow, SourcePreferenceRow, SourceSettingRow,
};
use super::{Backup, ExtensionRef, VERSION};
use crate::error::ServiceResult;
use crate::now;
use crate::settings::Settings;
use sqlx::SqlitePool;

pub async fn export(
    pool: &SqlitePool,
    settings: &Settings,
    app_version: &str,
    extensions: Vec<ExtensionRef>,
) -> ServiceResult<Backup> {
    // Every manga row, not just the ones backing a library entry. A manga the
    // user only read or opened still has read_chapter, read_progress and
    // reader_override rows pointing at it, and restoring those without their
    // titles and covers leaves history the app cannot render.
    let mut tx = pool.begin().await?;

    let manga = sqlx::query_as!(
        MangaRow,
        r#"SELECT source_id, manga_id, title, cover_url, description,
                  authors, artists, tags, status, cached_at
           FROM manga"#
    )
    .fetch_all(&mut *tx)
    .await?;

    let library = sqlx::query_as!(
        LibraryEntryRow,
        r#"SELECT source_id, manga_id, added_at,
                  cached_total_chapters, last_checked_at, updates_cleared_at
           FROM library_entry"#
    )
    .fetch_all(&mut *tx)
    .await?;

    let categories = sqlx::query_as!(
        CategoryRow,
        r#"SELECT id, name, sort_order, hidden, locked, is_default, skip_updates,
                  sort_mode, color, icon
           FROM category"#
    )
    .fetch_all(&mut *tx)
    .await?;

    let entry_categories = sqlx::query_as!(
        EntryCategoryRow,
        "SELECT source_id, manga_id, category_id FROM library_entry_category"
    )
    .fetch_all(&mut *tx)
    .await?;

    let read_chapters = sqlx::query_as!(
        ReadChapterRow,
        "SELECT source_id, manga_id, chapter_id, read_at FROM read_chapter"
    )
    .fetch_all(&mut *tx)
    .await?;

    let progress = sqlx::query_as!(
        ProgressRow,
        r#"SELECT source_id, manga_id, last_chapter_id, last_page,
                  last_chapter_done, updated_at
           FROM read_progress"#
    )
    .fetch_all(&mut *tx)
    .await?;

    let source_preferences = sqlx::query_as!(
        SourcePreferenceRow,
        "SELECT source_id, enabled, private, blur_covers, skip_updates, hide_from_search,
                default_category_id
         FROM source_preference"
    )
    .fetch_all(&mut *tx)
    .await?;

    let source_settings = sqlx::query_as!(
        SourceSettingRow,
        "SELECT source_id, key, value FROM source_setting"
    )
    .fetch_all(&mut *tx)
    .await?;

    let reader_overrides = sqlx::query_as!(
        ReaderOverrideRow,
        "SELECT source_id, manga_id, data FROM reader_override"
    )
    .fetch_all(&mut *tx)
    .await?;

    let repositories = sqlx::query_as!(
        RepositoryRow,
        "SELECT url, name, added_at FROM extension_repository"
    )
    .fetch_all(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(Backup {
        version: VERSION,
        created_at: now(),
        app_version: app_version.to_owned(),
        settings: settings.clone(),
        extensions,
        manga,
        library,
        categories,
        entry_categories,
        read_chapters,
        progress,
        source_preferences,
        source_settings,
        reader_overrides,
        repositories,
    })
}
