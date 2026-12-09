use crate::error::ServiceResult;
use crate::now;
use chrono::{DateTime, Utc};
pub use nomanga_dto::history::{ContinueReadingItem, ReadProgress};
use sqlx::{Row, SqlitePool};

pub async fn update_progress(
    pool: &SqlitePool,
    source_id: &str,
    manga_id: &str,
    chapter_id: &str,
    page: i64,
    chapter_done: bool,
) -> ServiceResult<()> {
    let updated_at = now();
    let done = chapter_done as i64;
    sqlx::query!(
        "INSERT INTO read_progress
            (source_id, manga_id, last_chapter_id, last_page,
             last_chapter_done, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)
         ON CONFLICT (source_id, manga_id) DO UPDATE SET
             last_chapter_id = excluded.last_chapter_id,
             last_page = excluded.last_page,
             last_chapter_done = excluded.last_chapter_done,
             updated_at = excluded.updated_at",
        source_id,
        manga_id,
        chapter_id,
        page,
        done,
        updated_at
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn get_progress(
    pool: &SqlitePool,
    source_id: &str,
    manga_id: &str,
) -> ServiceResult<Option<ReadProgress>> {
    let row = sqlx::query!(
        r#"SELECT source_id, manga_id, last_chapter_id, last_page,
              last_chapter_done, updated_at AS "updated_at: DateTime<Utc>"
       FROM read_progress
       WHERE source_id = ? AND manga_id = ?"#,
        source_id,
        manga_id
    )
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|r| ReadProgress {
        source_id: r.source_id,
        manga_id: r.manga_id,
        last_chapter_id: r.last_chapter_id,
        last_page: r.last_page as i32,
        last_chapter_done: r.last_chapter_done != 0,
        updated_at: r.updated_at,
    }))
}

pub async fn finish_chapter(
    pool: &SqlitePool,
    source_id: &str,
    manga_id: &str,
    chapter_id: &str,
    last_page: i64,
) -> ServiceResult<()> {
    let ts = now();
    let mut tx = pool.begin().await?;

    sqlx::query!(
        "INSERT INTO read_chapter (source_id, manga_id, chapter_id, read_at)
         VALUES (?, ?, ?, ?)
         ON CONFLICT (source_id, manga_id, chapter_id) DO NOTHING",
        source_id,
        manga_id,
        chapter_id,
        ts
    )
    .execute(&mut *tx)
    .await?;

    sqlx::query!(
        "INSERT INTO read_progress
            (source_id, manga_id, last_chapter_id, last_page,
             last_chapter_done, updated_at)
         VALUES (?, ?, ?, ?, 1, ?)
         ON CONFLICT (source_id, manga_id) DO UPDATE SET
             last_chapter_id = excluded.last_chapter_id,
             last_page = excluded.last_page,
             last_chapter_done = 1,
             updated_at = excluded.updated_at",
        source_id,
        manga_id,
        chapter_id,
        last_page,
        ts
    )
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(())
}

pub async fn remove_progress(
    pool: &SqlitePool,
    source_id: &str,
    manga_id: &str,
) -> ServiceResult<()> {
    sqlx::query!(
        "DELETE FROM read_progress WHERE source_id = ? AND manga_id = ?",
        source_id,
        manga_id
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn remove_progress_many(
    pool: &SqlitePool,
    entries: &[(&str, &str)],
) -> ServiceResult<()> {
    if entries.is_empty() {
        return Ok(());
    }

    let mut tx = pool.begin().await?;
    for (source_id, manga_id) in entries {
        sqlx::query!(
            "DELETE FROM read_progress WHERE source_id = ? AND manga_id = ?",
            source_id,
            manga_id
        )
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn continue_reading(
    pool: &SqlitePool,
    limit: i64,
) -> ServiceResult<Vec<ContinueReadingItem>> {
    let rows = sqlx::query(
        "SELECT rp.source_id, rp.manga_id, m.title, m.cover_url,
                rp.last_chapter_id, rp.last_page, rp.last_chapter_done,
                cc.title AS last_chapter_title,
                rp.updated_at
         FROM read_progress rp
         JOIN manga m
           ON m.source_id = rp.source_id AND m.manga_id = rp.manga_id
         LEFT JOIN cached_chapter cc
           ON cc.source_id = rp.source_id
          AND cc.manga_id = rp.manga_id
          AND cc.chapter_id = rp.last_chapter_id
         LEFT JOIN source_preference sp
           ON sp.source_id = rp.source_id
         WHERE COALESCE(sp.private, 0) = 0
           AND NOT EXISTS (
               SELECT 1 FROM library_entry_category lec
                 JOIN category c ON c.id = lec.category_id
                WHERE lec.source_id = rp.source_id
                  AND lec.manga_id = rp.manga_id
                  AND (c.hidden = 1 OR c.locked = 1))
         ORDER BY rp.updated_at DESC
         LIMIT ?",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;

    rows.into_iter()
        .map(|r| -> ServiceResult<ContinueReadingItem> {
            Ok(ContinueReadingItem {
                source_id: r.try_get("source_id")?,
                manga_id: r.try_get("manga_id")?,
                title: r.try_get("title")?,
                cover_url: r.try_get("cover_url")?,
                last_chapter_id: r.try_get("last_chapter_id")?,
                last_chapter_title: r.try_get::<Option<String>, _>("last_chapter_title")?,
                last_page: r.try_get::<i64, _>("last_page")? as i32,
                last_chapter_done: r.try_get::<i64, _>("last_chapter_done")? != 0,
                updated_at: r.try_get::<DateTime<Utc>, _>("updated_at")?,
            })
        })
        .collect()
}
