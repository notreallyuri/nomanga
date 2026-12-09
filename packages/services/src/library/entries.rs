use crate::cache::manga::{upsert_manga, upsert_manga_listing};
use crate::error::{ServiceError, ServiceResult};
use crate::now;
use chrono::{DateTime, Utc};
use nomanga_core::data::manga::{Manga, MangaSimple};
pub use nomanga_dto::library::{
    CategoryFilter, EntryRef, LibraryItem, LibrarySearch, LibrarySearchField,
};
use sqlx::{Row, SqlitePool};

fn search_field_as_str(field: LibrarySearchField) -> &'static str {
    match field {
        LibrarySearchField::Title => "title",
        LibrarySearchField::Author => "author",
        LibrarySearchField::Artist => "artist",
        LibrarySearchField::Tag => "tag",
        LibrarySearchField::Description => "description",
    }
}

fn escape_like(query: &str) -> String {
    query
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

async fn insert_entry<'e, E>(
    executor: E,
    source_id: &str,
    manga_id: &str,
    total_chapters: Option<i32>,
) -> ServiceResult<bool>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let added_at = now();

    let result = sqlx::query!(
        "INSERT INTO library_entry (source_id, manga_id, added_at, cached_total_chapters)
         VALUES (?, ?, ?, COALESCE(?, 0))
         ON CONFLICT (source_id, manga_id) DO NOTHING",
        source_id,
        manga_id,
        added_at,
        total_chapters
    )
    .execute(executor)
    .await?;

    Ok(result.rows_affected() > 0)
}

async fn assign_default_category<'e, E>(
    executor: E,
    source_id: &str,
    manga_id: &str,
) -> ServiceResult<()>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    // A category picked for this source wins over the library-wide default. A
    // stale id (its category was deleted) falls through to the default.
    sqlx::query!(
        "INSERT INTO library_entry_category (source_id, manga_id, category_id)
         SELECT ?, ?, c.id FROM category c
          WHERE c.id = COALESCE(
                    (SELECT sp.default_category_id FROM source_preference sp
                      WHERE sp.source_id = ?
                        AND sp.default_category_id IN (SELECT id FROM category)),
                    (SELECT id FROM category WHERE is_default = 1))
         ON CONFLICT DO NOTHING",
        source_id,
        manga_id,
        source_id
    )
    .execute(executor)
    .await?;

    Ok(())
}

pub async fn add_listing_to_library(
    pool: &SqlitePool,
    source_id: &str,
    item: &MangaSimple,
) -> ServiceResult<()> {
    let mut tx = pool.begin().await?;
    upsert_manga_listing(&mut *tx, source_id, item).await?;
    if insert_entry(&mut *tx, source_id, &item.id, None).await? {
        assign_default_category(&mut *tx, source_id, &item.id).await?;
    }
    tx.commit().await?;

    Ok(())
}

pub async fn add_manga_to_library(
    pool: &SqlitePool,
    source_id: &str,
    manga: &Manga,
    total_chapters: Option<i32>,
) -> ServiceResult<()> {
    let mut tx = pool.begin().await?;
    upsert_manga(&mut *tx, source_id, manga).await?;
    if insert_entry(&mut *tx, source_id, &manga.id, total_chapters).await? {
        assign_default_category(&mut *tx, source_id, &manga.id).await?;
    }
    tx.commit().await?;

    Ok(())
}

pub async fn add_to_library(
    pool: &SqlitePool,
    source_id: &str,
    manga_id: &str,
    total_chapters: Option<i32>,
) -> ServiceResult<()> {
    let mut tx = pool.begin().await?;

    let cached = sqlx::query_scalar!(
        "select manga_id from manga where source_id = ? and manga_id = ?",
        source_id,
        manga_id
    )
    .fetch_optional(&mut *tx)
    .await?;

    if cached.is_none() {
        return Err(ServiceError::MangaNotCached {
            source_id: source_id.to_owned(),
            manga_id: manga_id.to_owned(),
        });
    }

    if insert_entry(&mut *tx, source_id, manga_id, total_chapters).await? {
        assign_default_category(&mut *tx, source_id, manga_id).await?;
    }
    tx.commit().await?;

    Ok(())
}

pub async fn remove_from_library(
    pool: &SqlitePool,
    source_id: &str,
    manga_id: &str,
) -> ServiceResult<()> {
    let mut tx = pool.begin().await?;

    sqlx::query!(
        "DELETE FROM library_entry WHERE source_id = ? AND manga_id = ?",
        source_id,
        manga_id
    )
    .execute(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM cached_chapter WHERE source_id = ? AND manga_id = ?")
        .bind(source_id)
        .bind(manga_id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    Ok(())
}

pub async fn is_in_library(
    pool: &SqlitePool,
    source_id: &str,
    manga_id: &str,
) -> ServiceResult<bool> {
    let row = sqlx::query_scalar!(
        "SELECT 1 FROM library_entry WHERE source_id = ? AND manga_id = ?",
        source_id,
        manga_id
    )
    .fetch_optional(pool)
    .await?;

    Ok(row.is_some())
}

pub async fn list_library(
    pool: &SqlitePool,
    filter: &CategoryFilter,
    search: Option<&LibrarySearch>,
) -> ServiceResult<Vec<LibraryItem>> {
    let (mode, category_id) = match filter {
        CategoryFilter::All => ("all", String::new()),
        CategoryFilter::Uncategorized => ("none", String::new()),
        CategoryFilter::Category { id } => ("category", id.clone()),
    };

    // An empty field short-circuits the whole search branch, so the unfiltered
    // listing keeps its original plan.
    let (field, pattern) = match search.filter(|s| !s.query.trim().is_empty()) {
        Some(s) => (
            search_field_as_str(s.field),
            format!("%{}%", escape_like(s.query.trim())),
        ),
        None => ("", String::new()),
    };

    let mut rows = sqlx::query(
        r#"SELECT le.source_id, le.manga_id, m.title, m.cover_url,
                  le.added_at, le.cached_total_chapters,
                  (SELECT COUNT(*) FROM read_chapter rc
                    WHERE rc.source_id = le.source_id
                      AND rc.manga_id = le.manga_id) AS read_chapters
           FROM library_entry le
           JOIN manga m ON m.source_id = le.source_id AND m.manga_id = le.manga_id
           WHERE CASE ?
               WHEN 'all' THEN NOT EXISTS (
                   SELECT 1 FROM library_entry_category lec
                     JOIN category c ON c.id = lec.category_id
                    WHERE lec.source_id = le.source_id AND lec.manga_id = le.manga_id
                      AND (c.hidden = 1 OR c.locked = 1))
               WHEN 'none' THEN NOT EXISTS (
                   SELECT 1 FROM library_entry_category lec
                    WHERE lec.source_id = le.source_id AND lec.manga_id = le.manga_id)
               ELSE EXISTS (
                   SELECT 1 FROM library_entry_category lec
                    WHERE lec.source_id = le.source_id AND lec.manga_id = le.manga_id
                      AND lec.category_id = ?)
                AND NOT EXISTS (
                   SELECT 1 FROM library_entry_category lec2
                     JOIN category c2 ON c2.id = lec2.category_id
                    WHERE lec2.source_id = le.source_id AND lec2.manga_id = le.manga_id
                      AND lec2.category_id != ? AND c2.locked = 1)
           END
             AND (? = '' OR CASE ?
                 WHEN 'title' THEN m.title LIKE ? ESCAPE '\'
                 WHEN 'description' THEN m.description LIKE ? ESCAPE '\'
                 WHEN 'author' THEN EXISTS (
                     SELECT 1 FROM json_each(m.authors) WHERE value LIKE ? ESCAPE '\')
                 WHEN 'artist' THEN EXISTS (
                     SELECT 1 FROM json_each(m.artists) WHERE value LIKE ? ESCAPE '\')
                 WHEN 'tag' THEN EXISTS (
                     SELECT 1 FROM json_each(m.tags) WHERE value LIKE ? ESCAPE '\')
             END)
           ORDER BY le.added_at DESC"#,
    )
    .bind(mode)
    .bind(&category_id)
    .bind(&category_id)
    .bind(field)
    .bind(field)
    .bind(&pattern)
    .bind(&pattern)
    .bind(&pattern)
    .bind(&pattern)
    .bind(&pattern)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|row| -> Result<LibraryItem, sqlx::Error> {
        Ok(LibraryItem {
            source_id: row.try_get("source_id")?,
            manga_id: row.try_get("manga_id")?,
            title: row.try_get("title")?,
            cover_url: row.try_get("cover_url")?,
            added_at: row.try_get::<DateTime<Utc>, _>("added_at")?,
            cached_total_chapters: row.try_get("cached_total_chapters")?,
            read_chapters: row.try_get("read_chapters")?,
        })
    })
    .collect::<Result<Vec<_>, _>>()?;

    if let CategoryFilter::Category { id } = filter {
        let sort = sqlx::query_scalar!("SELECT sort_mode FROM category WHERE id = ?", id)
            .fetch_optional(pool)
            .await?;

        match sort.as_deref() {
            Some("title") => {
                rows.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
            }
            Some("unread") => {
                rows.sort_by_key(|i| std::cmp::Reverse(i.cached_total_chapters - i.read_chapters))
            }
            _ => {}
        }
    }

    Ok(rows)
}
