use super::*;
use crate::db::open_in_memory;
use crate::error::ServiceError;
use crate::settings::Settings;
use sqlx::SqlitePool;

async fn seed(pool: &SqlitePool, manga_id: &str, progress_at: &str) {
    sqlx::query!(
        "INSERT INTO manga (source_id, manga_id, title, cover_url, cached_at)
         VALUES ('src', ?, 'Title', 'https://c/x.jpg', '2026-01-01T00:00:00Z')",
        manga_id
    )
    .execute(pool)
    .await
    .unwrap();

    sqlx::query!(
        "INSERT INTO library_entry (source_id, manga_id, added_at)
         VALUES ('src', ?, '2026-01-01T00:00:00Z')",
        manga_id
    )
    .execute(pool)
    .await
    .unwrap();

    sqlx::query!(
        "INSERT INTO read_progress (source_id, manga_id, last_chapter_id, last_page,
                                    last_chapter_done, updated_at)
         VALUES ('src', ?, 'c5', 3, 0, ?)",
        manga_id,
        progress_at
    )
    .execute(pool)
    .await
    .unwrap();
}

async fn snapshot(pool: &SqlitePool) -> Backup {
    export(pool, &Settings::default(), "0.1.0", vec![])
        .await
        .unwrap()
}

fn tempfile(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("nomanga-backup-{}-{name}", uuid::Uuid::new_v4()))
}

#[tokio::test]
async fn round_trips_through_a_gzipped_file() {
    let pool = open_in_memory().await.unwrap();
    seed(&pool, "m1", "2026-01-02T00:00:00Z").await;

    let path = tempfile("a.backup");
    write_file(&path, &snapshot(&pool).await).unwrap();
    let restored = read_file(&path).unwrap();

    assert_eq!(restored.version, VERSION);
    assert_eq!(restored.library.len(), 1);
    assert_eq!(restored.manga.len(), 1);
    assert_eq!(restored.manga[0].title, "Title");
}

#[tokio::test]
async fn carries_manga_the_user_read_but_never_added_to_the_library() {
    let source = open_in_memory().await.unwrap();
    seed(&source, "m1", "2026-01-01T00:00:00Z").await;
    sqlx::query!(
        "INSERT INTO manga (source_id, manga_id, title, cover_url, cached_at)
         VALUES ('src', 'm2', 'Read Only', 'https://c/y.jpg', '2026-01-01T00:00:00Z')"
    )
    .execute(&source)
    .await
    .unwrap();
    sqlx::query!(
        "INSERT INTO read_chapter (source_id, manga_id, chapter_id, read_at)
         VALUES ('src', 'm2', 'c1', '2026-01-01T00:00:00Z')"
    )
    .execute(&source)
    .await
    .unwrap();

    let backup = snapshot(&source).await;
    assert_eq!(backup.manga.len(), 2);
    assert_eq!(backup.library.len(), 1);

    let target = open_in_memory().await.unwrap();
    import(&target, &backup, ImportMode::Merge, &[])
        .await
        .unwrap();

    let titles: Vec<String> = sqlx::query_scalar!("SELECT title FROM manga ORDER BY manga_id")
        .fetch_all(&target)
        .await
        .unwrap();
    assert_eq!(titles, vec!["Title".to_owned(), "Read Only".to_owned()]);
}

#[tokio::test]
async fn rejects_a_backup_from_a_newer_version() {
    let pool = open_in_memory().await.unwrap();
    let mut backup = snapshot(&pool).await;
    backup.version = VERSION + 1;

    let path = tempfile("future.backup");
    write_file(&path, &backup).unwrap();

    assert!(matches!(
        read_file(&path),
        Err(ServiceError::BackupVersion { .. })
    ));
}

#[tokio::test]
async fn merge_restores_into_an_empty_database() {
    let source = open_in_memory().await.unwrap();
    seed(&source, "m1", "2026-01-02T00:00:00Z").await;
    let backup = snapshot(&source).await;

    let target = open_in_memory().await.unwrap();
    let report = import(&target, &backup, ImportMode::Merge, &[])
        .await
        .unwrap();

    assert_eq!(report.entries, 1);
    let count = sqlx::query_scalar!("SELECT COUNT(*) FROM library_entry")
        .fetch_one(&target)
        .await
        .unwrap();
    assert_eq!(count, 1);
}

#[tokio::test]
async fn merge_does_not_rewind_further_local_progress() {
    let source = open_in_memory().await.unwrap();
    seed(&source, "m1", "2026-01-01T00:00:00Z").await;
    let backup = snapshot(&source).await;

    let target = open_in_memory().await.unwrap();
    seed(&target, "m1", "2026-06-01T00:00:00Z").await;
    sqlx::query!("UPDATE read_progress SET last_page = 99")
        .execute(&target)
        .await
        .unwrap();

    import(&target, &backup, ImportMode::Merge, &[])
        .await
        .unwrap();

    let page = sqlx::query_scalar!("SELECT last_page FROM read_progress")
        .fetch_one(&target)
        .await
        .unwrap();
    assert_eq!(page, 99, "older backup progress must not overwrite newer local progress");
}

#[tokio::test]
async fn merge_applies_newer_backup_progress() {
    let source = open_in_memory().await.unwrap();
    seed(&source, "m1", "2026-06-01T00:00:00Z").await;
    sqlx::query!("UPDATE read_progress SET last_page = 42")
        .execute(&source)
        .await
        .unwrap();
    let backup = snapshot(&source).await;

    let target = open_in_memory().await.unwrap();
    seed(&target, "m1", "2026-01-01T00:00:00Z").await;

    import(&target, &backup, ImportMode::Merge, &[])
        .await
        .unwrap();

    let page = sqlx::query_scalar!("SELECT last_page FROM read_progress")
        .fetch_one(&target)
        .await
        .unwrap();
    assert_eq!(page, 42);
}

#[tokio::test]
async fn merge_reuses_a_category_with_the_same_name() {
    let source = open_in_memory().await.unwrap();
    seed(&source, "m1", "2026-01-01T00:00:00Z").await;
    sqlx::query!("INSERT INTO category (id, name) VALUES ('remote-id', 'Reading')")
        .execute(&source)
        .await
        .unwrap();
    sqlx::query!(
        "INSERT INTO library_entry_category (source_id, manga_id, category_id)
         VALUES ('src', 'm1', 'remote-id')"
    )
    .execute(&source)
    .await
    .unwrap();
    let backup = snapshot(&source).await;

    let target = open_in_memory().await.unwrap();
    seed(&target, "m1", "2026-01-01T00:00:00Z").await;
    sqlx::query!("INSERT INTO category (id, name) VALUES ('local-id', 'Reading')")
        .execute(&target)
        .await
        .unwrap();

    let report = import(&target, &backup, ImportMode::Merge, &[])
        .await
        .unwrap();

    assert_eq!(report.categories, 0, "same-named category must not duplicate");
    let names = sqlx::query_scalar!("SELECT COUNT(*) FROM category")
        .fetch_one(&target)
        .await
        .unwrap();
    assert_eq!(names, 1);

    // The membership row must be remapped onto the local category id.
    let linked = sqlx::query_scalar!(
        "SELECT category_id FROM library_entry_category WHERE manga_id = 'm1'"
    )
    .fetch_one(&target)
    .await
    .unwrap();
    assert_eq!(linked, "local-id");
}

#[tokio::test]
async fn merge_keeps_the_local_default_category() {
    let source = open_in_memory().await.unwrap();
    sqlx::query!("INSERT INTO category (id, name, is_default) VALUES ('r', 'Remote', 1)")
        .execute(&source)
        .await
        .unwrap();
    let backup = snapshot(&source).await;

    let target = open_in_memory().await.unwrap();
    sqlx::query!("INSERT INTO category (id, name, is_default) VALUES ('l', 'Local', 1)")
        .execute(&target)
        .await
        .unwrap();

    import(&target, &backup, ImportMode::Merge, &[])
        .await
        .unwrap();

    let default_id = sqlx::query_scalar!("SELECT id FROM category WHERE is_default = 1")
        .fetch_one(&target)
        .await
        .unwrap();
    assert_eq!(default_id, "l");
}

#[tokio::test]
async fn replace_drops_local_entries_absent_from_the_backup() {
    let source = open_in_memory().await.unwrap();
    seed(&source, "m1", "2026-01-01T00:00:00Z").await;
    let backup = snapshot(&source).await;

    let target = open_in_memory().await.unwrap();
    seed(&target, "m2", "2026-01-01T00:00:00Z").await;

    import(&target, &backup, ImportMode::Replace, &[])
        .await
        .unwrap();

    let ids: Vec<String> = sqlx::query_scalar!("SELECT manga_id FROM library_entry")
        .fetch_all(&target)
        .await
        .unwrap();
    assert_eq!(ids, vec!["m1".to_owned()]);
}

#[tokio::test]
async fn carries_repositories_and_leaves_local_ones_alone_on_merge() {
    let source = open_in_memory().await.unwrap();
    crate::extension::repository::add(&source, "https://a.example/index.json", "A")
        .await
        .unwrap();
    let backup = snapshot(&source).await;
    assert_eq!(backup.repositories.len(), 1);

    let target = open_in_memory().await.unwrap();
    crate::extension::repository::add(&target, "https://b.example/index.json", "B")
        .await
        .unwrap();

    import(&target, &backup, ImportMode::Merge, &[])
        .await
        .unwrap();

    let merged = crate::extension::repository::list(&target).await.unwrap();
    let mut urls: Vec<&str> = merged.iter().map(|r| r.url.as_str()).collect();
    urls.sort_unstable();
    assert_eq!(
        urls,
        vec!["https://a.example/index.json", "https://b.example/index.json"]
    );

    import(&target, &backup, ImportMode::Replace, &[])
        .await
        .unwrap();

    let replaced = crate::extension::repository::list(&target).await.unwrap();
    assert_eq!(replaced.len(), 1);
    assert_eq!(replaced[0].url, "https://a.example/index.json");
}

#[tokio::test]
async fn reads_a_backup_written_before_repositories_existed() {
    let pool = open_in_memory().await.unwrap();
    let backup = snapshot(&pool).await;

    let mut json = serde_json::to_value(&backup).unwrap();
    json.as_object_mut().unwrap().remove("repositories");

    let older: Backup = serde_json::from_value(json).unwrap();
    assert!(older.repositories.is_empty());
}

#[tokio::test]
async fn reports_extensions_the_backup_needs_but_this_device_lacks() {
    let pool = open_in_memory().await.unwrap();
    let mut backup = snapshot(&pool).await;
    backup.extensions = vec![
        ExtensionRef { id: "dev.yuri.mainpack".into(), version: "1.0".into() },
        ExtensionRef { id: "dev.yuri.nsfwpack".into(), version: "1.0".into() },
    ];

    let report = import(
        &pool,
        &backup,
        ImportMode::Merge,
        &["dev.yuri.mainpack".to_owned()],
    )
    .await
    .unwrap();

    assert_eq!(report.missing_extensions.len(), 1);
    assert_eq!(report.missing_extensions[0].id, "dev.yuri.nsfwpack");
}

async fn exec(pool: &SqlitePool, sql: &'static str) {
    sqlx::query(sql).execute(pool).await.unwrap();
}

#[tokio::test]
async fn merge_survives_a_locally_renamed_category_and_remaps_source_defaults() {
    let source = open_in_memory().await.unwrap();
    seed(&source, "m1", "2026-01-01T00:00:00Z").await;
    exec(&source, "INSERT INTO category (id, name) VALUES ('shared-id', 'Reading')").await;
    exec(&source, "INSERT INTO category (id, name) VALUES ('remote-fav', 'Favorites')").await;
    exec(
        &source,
        "INSERT INTO library_entry_category (source_id, manga_id, category_id)
         VALUES ('src', 'm1', 'shared-id')",
    )
    .await;
    exec(
        &source,
        "INSERT INTO source_preference (source_id, default_category_id)
         VALUES ('src', 'remote-fav')",
    )
    .await;
    let mut backup = snapshot(&source).await;
    let mut orphan = backup.source_preferences[0].clone();
    orphan.source_id = "other".into();
    orphan.default_category_id = Some("ghost".into());
    backup.source_preferences.push(orphan);

    let target = open_in_memory().await.unwrap();
    seed(&target, "m1", "2026-01-01T00:00:00Z").await;
    exec(&target, "INSERT INTO category (id, name) VALUES ('shared-id', 'Now Reading')").await;
    exec(&target, "INSERT INTO category (id, name) VALUES ('local-fav', 'Favorites')").await;

    let report = import(&target, &backup, ImportMode::Merge, &[])
        .await
        .unwrap();
    assert_eq!(report.categories, 1);

    let renamed: String = sqlx::query_scalar("SELECT name FROM category WHERE id = 'shared-id'")
        .fetch_one(&target)
        .await
        .unwrap();
    assert_eq!(renamed, "Now Reading");

    let reading_id: String = sqlx::query_scalar("SELECT id FROM category WHERE name = 'Reading'")
        .fetch_one(&target)
        .await
        .unwrap();
    assert_ne!(reading_id, "shared-id");

    let linked: Vec<String> = sqlx::query_scalar(
        "SELECT category_id FROM library_entry_category WHERE manga_id = 'm1'",
    )
    .fetch_all(&target)
    .await
    .unwrap();
    assert_eq!(linked, vec![reading_id]);

    let default_for = |source_id: &'static str| {
        sqlx::query_scalar::<_, Option<String>>(
            "SELECT default_category_id FROM source_preference WHERE source_id = ?",
        )
        .bind(source_id)
        .fetch_one(&target)
    };
    assert_eq!(default_for("src").await.unwrap().as_deref(), Some("local-fav"));
    assert_eq!(default_for("other").await.unwrap(), None);
}

#[test]
fn refuses_a_backup_that_decompresses_past_the_limit() {
    use flate2::{Compression, write::GzEncoder};
    use std::io::Write;

    let path = tempfile("bomb.backup");
    let mut encoder = GzEncoder::new(
        std::fs::File::create(&path).unwrap(),
        Compression::fast(),
    );
    let chunk = vec![b' '; 1024 * 1024];
    for _ in 0..(file::MAX_BACKUP_DECOMPRESSED_BYTES / chunk.len() as u64 + 1) {
        encoder.write_all(&chunk).unwrap();
    }
    encoder.finish().unwrap();

    assert!(std::fs::metadata(&path).unwrap().len() < 1024 * 1024);
    assert!(matches!(
        read_file(&path),
        Err(ServiceError::BackupTooLarge { .. })
    ));
}

#[tokio::test]
async fn write_file_leaves_no_temp_files_behind() {
    let pool = open_in_memory().await.unwrap();
    let dir = tempfile("dir");
    let path = dir.join("a.backup");

    write_file(&path, &snapshot(&pool).await).unwrap();
    write_file(&path, &snapshot(&pool).await).unwrap();

    let names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, vec!["a.backup".to_owned()]);
}

fn category(id: &str, name: &str, locked: i64, is_default: i64) -> rows::CategoryRow {
    rows::CategoryRow {
        id: id.into(),
        name: name.into(),
        sort_order: 0,
        hidden: 0,
        locked,
        is_default,
        skip_updates: 0,
        sort_mode: "added".into(),
        color: None,
        icon: None,
    }
}

async fn count(pool: &SqlitePool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

#[tokio::test]
async fn replace_clears_cached_chapters_and_source_caches() {
    let source = open_in_memory().await.unwrap();
    let backup = snapshot(&source).await;

    let target = open_in_memory().await.unwrap();
    exec(
        &target,
        "INSERT INTO cached_chapter (source_id, manga_id, chapter_id, number, title, language,
                                     upload_date, url, first_seen_at)
         VALUES ('src', 'm1', 'c1', 1, 'One', 'en', '', 'https://c/1', '2026-01-01T00:00:00Z')",
    )
    .await;
    exec(
        &target,
        "INSERT INTO source_cache (source_id, kind, payload, source_version, cached_at)
         VALUES ('src', 'filters', '{}', '1', '2026-01-01T00:00:00Z')",
    )
    .await;

    import(&target, &backup, ImportMode::Replace, &[])
        .await
        .unwrap();

    assert_eq!(count(&target, "SELECT COUNT(*) FROM cached_chapter").await, 0);
    assert_eq!(count(&target, "SELECT COUNT(*) FROM source_cache").await, 0);
}

#[tokio::test]
async fn unlocks_categories_when_this_device_has_no_lock_password() {
    let source = open_in_memory().await.unwrap();
    let mut backup = snapshot(&source).await;
    backup.categories.push(category("secret", "Secret", 1, 0));

    let target = open_in_memory().await.unwrap();
    import(&target, &backup, ImportMode::Replace, &[])
        .await
        .unwrap();
    assert_eq!(
        count(&target, "SELECT locked FROM category WHERE id = 'secret'").await,
        0
    );

    let guarded = open_in_memory().await.unwrap();
    crate::library::lock::set_password(&guarded, None, "hunter2")
        .await
        .unwrap();
    import(&guarded, &backup, ImportMode::Replace, &[])
        .await
        .unwrap();
    assert_eq!(
        count(&guarded, "SELECT locked FROM category WHERE id = 'secret'").await,
        1
    );
}

#[tokio::test]
async fn survives_a_backup_with_two_default_categories() {
    let source = open_in_memory().await.unwrap();
    let mut backup = snapshot(&source).await;
    backup.categories.push(category("a", "First", 0, 1));
    backup.categories.push(category("b", "Second", 0, 7));

    let target = open_in_memory().await.unwrap();
    import(&target, &backup, ImportMode::Replace, &[])
        .await
        .unwrap();

    assert_eq!(count(&target, "SELECT COUNT(*) FROM category").await, 2);
    assert_eq!(
        count(&target, "SELECT COUNT(*) FROM category WHERE is_default = 1").await,
        1
    );
    assert_eq!(
        count(&target, "SELECT is_default FROM category WHERE id = 'a'").await,
        1
    );
}

#[tokio::test]
async fn normalizes_flag_columns_to_zero_or_one() {
    let source = open_in_memory().await.unwrap();
    seed(&source, "m1", "2026-01-01T00:00:00Z").await;
    exec(&source, "INSERT INTO source_preference (source_id) VALUES ('src')").await;
    let mut backup = snapshot(&source).await;

    let mut odd = category("odd", "Odd", 0, 0);
    odd.hidden = 9;
    odd.skip_updates = -3;
    backup.categories.push(odd);
    backup.progress[0].last_chapter_done = 42;
    let pref = &mut backup.source_preferences[0];
    pref.enabled = 5;
    pref.private = 2;
    pref.blur_covers = -1;
    pref.skip_updates = 3;
    pref.hide_from_search = 8;

    let target = open_in_memory().await.unwrap();
    import(&target, &backup, ImportMode::Replace, &[])
        .await
        .unwrap();

    assert_eq!(
        count(
            &target,
            "SELECT hidden * 10 + skip_updates FROM category WHERE id = 'odd'"
        )
        .await,
        11
    );
    assert_eq!(
        count(&target, "SELECT last_chapter_done FROM read_progress").await,
        1
    );
    assert_eq!(
        count(
            &target,
            "SELECT enabled + private + blur_covers + skip_updates + hide_from_search
               FROM source_preference"
        )
        .await,
        5
    );
}

#[tokio::test]
async fn sanitizes_colors_and_malformed_json_on_import() {
    let source = open_in_memory().await.unwrap();
    seed(&source, "m1", "2026-01-02T00:00:00Z").await;
    let mut backup = snapshot(&source).await;

    let mut unsafe_color = category("c1", "Unsafe", 0, 0);
    unsafe_color.color = Some("red; background: url(x)".into());
    let mut safe_color = category("c2", "Safe", 0, 0);
    safe_color.color = Some("#ABCDEF".into());
    backup.categories = vec![unsafe_color, safe_color];

    backup.manga[0].authors = "not json".into();
    backup.manga[0].artists = r#"{"a": 1}"#.into();
    backup.manga[0].tags = r#"["ok"]"#.into();

    let target = open_in_memory().await.unwrap();
    import(&target, &backup, ImportMode::Merge, &[])
        .await
        .unwrap();

    let colors: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT name, color FROM category ORDER BY name")
            .fetch_all(&target)
            .await
            .unwrap();
    assert_eq!(
        colors,
        vec![
            ("Safe".to_owned(), Some("#ABCDEF".to_owned())),
            ("Unsafe".to_owned(), None),
        ]
    );

    let (authors, artists, tags): (String, String, String) =
        sqlx::query_as("SELECT authors, artists, tags FROM manga WHERE manga_id = 'm1'")
            .fetch_one(&target)
            .await
            .unwrap();
    assert_eq!(authors, "[]");
    assert_eq!(artists, "[]");
    assert_eq!(tags, r#"["ok"]"#);

    let search = crate::library::LibrarySearch {
        field: crate::library::LibrarySearchField::Author,
        query: "x".into(),
    };
    crate::library::list_library(&target, &crate::library::CategoryFilter::All, Some(&search))
        .await
        .unwrap();
}

#[tokio::test]
async fn reports_only_rows_the_import_actually_wrote() {
    let source = open_in_memory().await.unwrap();
    seed(&source, "m1", "2026-01-01T00:00:00Z").await;
    exec(
        &source,
        "INSERT INTO read_chapter (source_id, manga_id, chapter_id, read_at)
         VALUES ('src', 'm1', 'c1', '2026-01-01T00:00:00Z')",
    )
    .await;
    let backup = snapshot(&source).await;

    let target = open_in_memory().await.unwrap();
    seed(&target, "m1", "2026-02-01T00:00:00Z").await;
    exec(
        &target,
        "INSERT INTO read_chapter (source_id, manga_id, chapter_id, read_at)
         VALUES ('src', 'm1', 'c1', '2026-01-01T00:00:00Z')",
    )
    .await;

    let report = import(&target, &backup, ImportMode::Merge, &[])
        .await
        .unwrap();

    assert_eq!(report.entries, 1);
    assert_eq!(report.read_chapters, 0, "the chapter was already marked read");
    assert_eq!(report.progress, 0, "local progress is newer and stays put");
}
