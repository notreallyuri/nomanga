use super::*;
use crate::cache::manga::cache_manga;
use crate::db::open_in_memory;
use crate::error::ServiceError;
use chrono::{DateTime, Utc};
use nomanga_core::data::chapter::Chapter;
use nomanga_core::data::manga::{Manga, MangaSimple, Status};

fn sample_chapter(id: &str, number: f32) -> Chapter {
    Chapter {
        id: id.to_owned(),
        title: format!("Chapter {number}"),
        manga_id: "m1".to_owned(),
        number,
        volume: None,
        language: "en".to_owned(),
        upload_date: String::new(),
        page_count: None,
        scanlator: None,
        url: "https://example.com/ch".to_owned(),
        is_locked: false,
    }
}

fn sample_manga(_source: &str, id: &str) -> Manga {
    Manga {
        id: id.to_owned(),
        title: "Test Manga".to_owned(),
        description: "desc".to_owned(),
        tags: vec![],
        cover_url: "https://example.com/c.jpg".to_owned(),
        author: vec!["Author".to_owned()],
        artist: vec![],
        status: Status::Ongoing,
        last_updated: String::new(),
        rating: None,
        views: None,
    }
}

#[tokio::test]
async fn add_requires_cache_then_lists() {
    let pool = open_in_memory().await.unwrap();

    let err = add_to_library(&pool, "src", "m1", None).await.unwrap_err();
    assert!(matches!(err, ServiceError::MangaNotCached { .. }));

    cache_manga(&pool, "src", &sample_manga("src", "m1"))
        .await
        .unwrap();
    add_to_library(&pool, "src", "m1", None).await.unwrap();

    assert!(is_in_library(&pool, "src", "m1").await.unwrap());
    let lib = list_library(&pool, &CategoryFilter::All, None).await.unwrap();
    assert_eq!(lib.len(), 1);
    assert_eq!(lib[0].title, "Test Manga");

    add_to_library(&pool, "src", "m1", None).await.unwrap();
    assert_eq!(
        list_library(&pool, &CategoryFilter::All, None)
            .await
            .unwrap()
            .len(),
        1
    );

    remove_from_library(&pool, "src", "m1").await.unwrap();
    assert!(!is_in_library(&pool, "src", "m1").await.unwrap());
}

#[tokio::test]
async fn add_listing_caches_without_clobbering_details() {
    let pool = open_in_memory().await.unwrap();

    let listing = MangaSimple {
        id: "m1".to_owned(),
        title: "From Search".to_owned(),
        description: None,
        cover_url: "https://example.com/list.jpg".to_owned(),
    };

    add_listing_to_library(&pool, "src", &listing)
        .await
        .unwrap();

    let lib = list_library(&pool, &CategoryFilter::All, None).await.unwrap();
    assert_eq!(lib.len(), 1);
    assert_eq!(lib[0].title, "From Search");

    cache_manga(&pool, "src", &sample_manga("src", "m1"))
        .await
        .unwrap();
    add_listing_to_library(&pool, "src", &listing)
        .await
        .unwrap();

    let (description, authors) = sqlx::query!(
        "SELECT description, authors FROM manga WHERE source_id = ? AND manga_id = ?",
        "src",
        "m1"
    )
    .fetch_one(&pool)
    .await
    .map(|r| (r.description, r.authors))
    .unwrap();

    assert_eq!(description, "desc");
    assert_eq!(authors, r#"["Author"]"#);
    assert_eq!(
        list_library(&pool, &CategoryFilter::All, None)
            .await
            .unwrap()
            .len(),
        1
    );
}

#[tokio::test]
async fn add_manga_caches_and_adds() {
    let pool = open_in_memory().await.unwrap();

    add_manga_to_library(&pool, "src", &sample_manga("src", "m1"), None)
        .await
        .unwrap();

    assert!(is_in_library(&pool, "src", "m1").await.unwrap());
    assert_eq!(
        list_library(&pool, &CategoryFilter::All, None).await.unwrap()[0].title,
        "Test Manga"
    );
}

#[tokio::test]
async fn categories_and_membership() {
    let pool = open_in_memory().await.unwrap();
    cache_manga(&pool, "src", &sample_manga("src", "m1"))
        .await
        .unwrap();
    add_to_library(&pool, "src", "m1", None).await.unwrap();

    let favorites = create_category(&pool, "Favorites").await.unwrap();
    let filter = CategoryFilter::Category {
        id: favorites.id.clone(),
    };

    assert_eq!(
        list_library(&pool, &CategoryFilter::Uncategorized, None)
            .await
            .unwrap()
            .len(),
        1
    );

    assign_category(&pool, "src", "m1", &favorites.id)
        .await
        .unwrap();

    assert_eq!(list_library(&pool, &filter, None).await.unwrap().len(), 1);
    assert_eq!(
        list_library(&pool, &CategoryFilter::Uncategorized, None)
            .await
            .unwrap()
            .len(),
        0
    );

    remove_from_library(&pool, "src", "m1").await.unwrap();
    assert_eq!(list_library(&pool, &filter, None).await.unwrap().len(), 0);
}

#[tokio::test]
async fn category_crud() {
    let pool = open_in_memory().await.unwrap();

    let reading = create_category(&pool, "Reading").await.unwrap();
    let done = create_category(&pool, "Done").await.unwrap();

    assert_eq!(reading.sort_order, 0);
    assert_eq!(done.sort_order, 1);

    let err = create_category(&pool, "Reading").await.unwrap_err();
    assert!(matches!(err, ServiceError::CategoryExists { .. }));

    rename_category(&pool, &reading.id, "Currently reading")
        .await
        .unwrap();

    let err = rename_category(&pool, "missing", "Whatever")
        .await
        .unwrap_err();
    assert!(matches!(err, ServiceError::CategoryNotFound { .. }));

    reorder_categories(&pool, &[&done.id, &reading.id])
        .await
        .unwrap();

    let categories = list_categories(&pool).await.unwrap();
    assert_eq!(categories[0].name, "Done");
    assert_eq!(categories[1].name, "Currently reading");

    delete_category(&pool, &done.id).await.unwrap();
    assert_eq!(list_categories(&pool).await.unwrap().len(), 1);
}

#[tokio::test]
async fn entry_categories_are_replaced_wholesale() {
    let pool = open_in_memory().await.unwrap();
    cache_manga(&pool, "src", &sample_manga("src", "m1"))
        .await
        .unwrap();
    add_to_library(&pool, "src", "m1", None).await.unwrap();

    let a = create_category(&pool, "A").await.unwrap();
    let b = create_category(&pool, "B").await.unwrap();

    set_entry_categories(&pool, "src", "m1", &[&a.id, &b.id])
        .await
        .unwrap();
    assert_eq!(
        categories_for_entry(&pool, "src", "m1")
            .await
            .unwrap()
            .len(),
        2
    );

    set_entry_categories(&pool, "src", "m1", &[&b.id])
        .await
        .unwrap();
    assert_eq!(
        categories_for_entry(&pool, "src", "m1").await.unwrap(),
        vec![b.id]
    );

    set_entry_categories(&pool, "src", "m1", &[]).await.unwrap();
    assert!(
        categories_for_entry(&pool, "src", "m1")
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn read_counts_come_back_with_entries() {
    let pool = open_in_memory().await.unwrap();
    cache_manga(&pool, "src", &sample_manga("src", "m1"))
        .await
        .unwrap();
    add_to_library(&pool, "src", "m1", None).await.unwrap();

    let entry = &list_library(&pool, &CategoryFilter::All, None).await.unwrap()[0];
    assert_eq!(entry.read_chapters, 0);
    assert_eq!(entry.cached_total_chapters, 0);

    crate::history::mark_chapters_read(&pool, "src", "m1", &["c1", "c2"])
        .await
        .unwrap();

    let entry = &list_library(&pool, &CategoryFilter::All, None).await.unwrap()[0];
    assert_eq!(entry.read_chapters, 2);
}

#[tokio::test]
async fn updates_exclude_hidden_categories() {
    let pool = open_in_memory().await.unwrap();
    cache_manga(&pool, "src", &sample_manga("src", "m1"))
        .await
        .unwrap();
    add_to_library(&pool, "src", "m1", None).await.unwrap();

    let past = "2000-01-01T00:00:00Z".parse::<DateTime<Utc>>().unwrap();
    sqlx::query!(
        "UPDATE library_entry SET added_at = ? WHERE source_id = ? AND manga_id = ?",
        past,
        "src",
        "m1"
    )
    .execute(&pool)
    .await
    .unwrap();

    sync_chapters(&pool, "src", "m1", &[sample_chapter("c1", 1.0)])
        .await
        .unwrap();
    sync_chapters(
        &pool,
        "src",
        "m1",
        &[sample_chapter("c1", 1.0), sample_chapter("c2", 2.0)],
    )
    .await
    .unwrap();

    let updates = library_updates(&pool, 30).await.unwrap();
    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].new_count as usize, updates[0].chapters.len());
    assert_eq!(updates[0].chapters[0].chapter_id, "c2");

    let secret = create_category(&pool, "Secret").await.unwrap();
    update_category_options(
        &pool,
        &secret.id,
        &CategoryOptions {
            hidden: true,
            locked: false,
            is_default: false,
            skip_updates: false,
            sort_mode: CategorySort::Added,
            color: None,
            icon: None,
        },
    )
    .await
    .unwrap();
    set_entry_categories(&pool, "src", "m1", &[&secret.id])
        .await
        .unwrap();

    assert_eq!(library_updates(&pool, 30).await.unwrap().len(), 0);
}

#[tokio::test]
async fn searches_by_field_within_the_current_category() {
    use nomanga_core::data::manga::Tag;

    let pool = open_in_memory().await.unwrap();

    let mut first = sample_manga("src", "m1");
    first.title = "Blue Flag".to_owned();
    first.author = vec!["Kaito".to_owned()];
    first.artist = vec!["Kaito".to_owned()];
    first.tags = vec![Tag {
        id: "romance".to_owned(),
        label: "Romance".to_owned(),
    }];

    let mut second = sample_manga("src", "m2");
    second.title = "Red Sail".to_owned();
    second.author = vec!["Someone Else".to_owned()];
    second.tags = vec![Tag {
        id: "action".to_owned(),
        label: "Action".to_owned(),
    }];

    for manga in [&first, &second] {
        cache_manga(&pool, "src", manga).await.unwrap();
        add_to_library(&pool, "src", &manga.id, None).await.unwrap();
    }

    let search = |field, query: &str| LibrarySearch {
        field,
        query: query.to_owned(),
    };

    let found = |field, query: &str| {
        let search = search(field, query);
        let pool = pool.clone();
        async move {
            list_library(&pool, &CategoryFilter::All, Some(&search))
                .await
                .unwrap()
                .into_iter()
                .map(|i| i.manga_id)
                .collect::<Vec<_>>()
        }
    };

    assert_eq!(found(LibrarySearchField::Title, "blue").await, ["m1"]);
    assert_eq!(found(LibrarySearchField::Author, "kaito").await, ["m1"]);
    assert_eq!(found(LibrarySearchField::Artist, "kaito").await, ["m1"]);
    assert_eq!(found(LibrarySearchField::Tag, "roman").await, ["m1"]);
    assert_eq!(found(LibrarySearchField::Tag, "action").await, ["m2"]);
    assert!(found(LibrarySearchField::Title, "nothing").await.is_empty());

    // Wildcards in the query are matched literally, not as patterns.
    assert!(found(LibrarySearchField::Title, "%").await.is_empty());

    // A blank query is not a filter at all.
    let all = list_library(
        &pool,
        &CategoryFilter::All,
        Some(&search(LibrarySearchField::Title, "   ")),
    )
    .await
    .unwrap();
    assert_eq!(all.len(), 2);

    // The search only ever looks inside the category being viewed.
    let category = crate::library::categories::create_category(&pool, "Shelf")
        .await
        .unwrap();
    assign_category(&pool, "src", "m2", &category.id).await.unwrap();

    let filter = CategoryFilter::Category {
        id: category.id.clone(),
    };
    assert!(
        list_library(&pool, &filter, Some(&search(LibrarySearchField::Title, "blue")))
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        list_library(&pool, &filter, Some(&search(LibrarySearchField::Title, "red")))
            .await
            .unwrap()
            .len(),
        1
    );
}

async fn muted_category(pool: &sqlx::SqlitePool, name: &str) -> String {
    let category = create_category(pool, name).await.unwrap();
    update_category_options(
        pool,
        &category.id,
        &CategoryOptions {
            hidden: false,
            locked: false,
            is_default: false,
            skip_updates: true,
            sort_mode: CategorySort::Added,
            color: None,
            icon: None,
        },
    )
    .await
    .unwrap();
    category.id
}

async fn enable_source(pool: &sqlx::SqlitePool, source_id: &str) {
    crate::source::preference::set(
        pool,
        &crate::source::preference::SourcePreference {
            enabled: true,
            ..crate::source::preference::SourcePreference::default_for(source_id)
        },
    )
    .await
    .unwrap();
}

async fn entry_in(pool: &sqlx::SqlitePool, manga_id: &str, categories: &[&str]) {
    enable_source(pool, "src").await;
    cache_manga(pool, "src", &sample_manga("src", manga_id))
        .await
        .unwrap();
    add_to_library(pool, "src", manga_id, None).await.unwrap();
    set_entry_categories(pool, "src", manga_id, categories)
        .await
        .unwrap();
}

async fn refreshed(pool: &sqlx::SqlitePool, scope: &RefreshScope) -> Vec<String> {
    entries_to_refresh(pool, scope, true)
        .await
        .unwrap()
        .into_iter()
        .map(|t| t.manga_id)
        .collect()
}

#[tokio::test]
async fn a_category_marked_to_skip_mutes_only_entries_filed_nowhere_else() {
    let pool = open_in_memory().await.unwrap();

    let finished = muted_category(&pool, "Finished").await;
    let reading = create_category(&pool, "Reading").await.unwrap().id;

    entry_in(&pool, "only-muted", &[&finished]).await;
    entry_in(&pool, "also-reading", &[&finished, &reading]).await;
    entry_in(&pool, "uncategorised", &[]).await;

    let targets = refreshed(&pool, &RefreshScope::All).await;

    // "all", not "any": a series still being read is not muted by also sitting
    // on an archived shelf, and an entry in no category has nothing saying so.
    assert!(!targets.contains(&"only-muted".to_owned()));
    assert!(targets.contains(&"also-reading".to_owned()));
    assert!(targets.contains(&"uncategorised".to_owned()));
}

#[tokio::test]
async fn every_category_muted_is_what_skips_an_entry() {
    let pool = open_in_memory().await.unwrap();

    let finished = muted_category(&pool, "Finished").await;
    let dropped = muted_category(&pool, "Dropped").await;

    entry_in(&pool, "m1", &[&finished, &dropped]).await;

    assert!(refreshed(&pool, &RefreshScope::All).await.is_empty());
}

#[tokio::test]
async fn naming_the_target_overrides_the_category_skip() {
    let pool = open_in_memory().await.unwrap();

    let finished = muted_category(&pool, "Finished").await;
    entry_in(&pool, "m1", &[&finished]).await;

    // The sweep respects it; asking for this shelf, or this entry, does not --
    // refusing to check something just pointed at reads as a broken button.
    assert!(refreshed(&pool, &RefreshScope::All).await.is_empty());

    let by_category = RefreshScope::Category {
        id: finished.clone(),
    };
    assert_eq!(refreshed(&pool, &by_category).await, ["m1"]);

    let by_entry = RefreshScope::Entries {
        entries: vec![EntryRef {
            source_id: "src".to_owned(),
            manga_id: "m1".to_owned(),
        }],
    };
    assert_eq!(refreshed(&pool, &by_entry).await, ["m1"]);
}

async fn cached_chapter_ids(pool: &sqlx::SqlitePool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT chapter_id FROM cached_chapter
          WHERE source_id = 'src' AND manga_id = 'm1' ORDER BY chapter_id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn cached_total(pool: &sqlx::SqlitePool) -> i64 {
    sqlx::query_scalar(
        "SELECT cached_total_chapters FROM library_entry
          WHERE source_id = 'src' AND manga_id = 'm1'",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn sync_chapters_skips_duplicate_ids_in_one_batch() {
    let pool = open_in_memory().await.unwrap();
    cache_manga(&pool, "src", &sample_manga("src", "m1"))
        .await
        .unwrap();
    add_to_library(&pool, "src", "m1", None).await.unwrap();

    let seeded = sync_chapters(
        &pool,
        "src",
        "m1",
        &[
            sample_chapter("c1", 1.0),
            sample_chapter("c2", 2.0),
            sample_chapter("c1", 1.0),
        ],
    )
    .await
    .unwrap();
    assert_eq!(seeded, 0);
    assert_eq!(cached_chapter_ids(&pool).await, ["c1", "c2"]);
    assert_eq!(cached_total(&pool).await, 2);

    let added = sync_chapters(
        &pool,
        "src",
        "m1",
        &[
            sample_chapter("c1", 1.0),
            sample_chapter("c2", 2.0),
            sample_chapter("c3", 3.0),
            sample_chapter("c3", 3.0),
        ],
    )
    .await
    .unwrap();
    assert_eq!(added, 1);
    assert_eq!(cached_chapter_ids(&pool).await, ["c1", "c2", "c3"]);
    assert_eq!(cached_total(&pool).await, 3);
}

#[tokio::test]
async fn sync_chapters_ignores_an_empty_scrape_after_seeding() {
    let pool = open_in_memory().await.unwrap();
    cache_manga(&pool, "src", &sample_manga("src", "m1"))
        .await
        .unwrap();
    add_to_library(&pool, "src", "m1", None).await.unwrap();

    sync_chapters(
        &pool,
        "src",
        "m1",
        &[sample_chapter("c1", 1.0), sample_chapter("c2", 2.0)],
    )
    .await
    .unwrap();

    assert_eq!(sync_chapters(&pool, "src", "m1", &[]).await.unwrap(), 0);
    assert_eq!(cached_chapter_ids(&pool).await, ["c1", "c2"]);
    assert_eq!(cached_total(&pool).await, 2);

    let added = sync_chapters(
        &pool,
        "src",
        "m1",
        &[
            sample_chapter("c1", 1.0),
            sample_chapter("c2", 2.0),
            sample_chapter("c3", 3.0),
        ],
    )
    .await
    .unwrap();
    assert_eq!(added, 1, "the empty scrape must not force a re-seed");
}

#[tokio::test]
async fn a_sibling_category_hides_entries_also_filed_under_a_locked_one() {
    let pool = open_in_memory().await.unwrap();
    for id in ["m1", "m2"] {
        cache_manga(&pool, "src", &sample_manga("src", id))
            .await
            .unwrap();
        add_to_library(&pool, "src", id, None).await.unwrap();
    }

    let open = create_category(&pool, "Open").await.unwrap();
    let vault = create_category(&pool, "Vault").await.unwrap();
    sqlx::query("UPDATE category SET locked = 1 WHERE id = ?")
        .bind(&vault.id)
        .execute(&pool)
        .await
        .unwrap();

    assign_category(&pool, "src", "m1", &open.id).await.unwrap();
    assign_category(&pool, "src", "m1", &vault.id).await.unwrap();
    assign_category(&pool, "src", "m2", &open.id).await.unwrap();

    let ids = |items: Vec<LibraryItem>| -> Vec<String> {
        items.into_iter().map(|i| i.manga_id).collect()
    };

    let in_open = list_library(&pool, &CategoryFilter::Category { id: open.id.clone() }, None)
        .await
        .unwrap();
    assert_eq!(ids(in_open), vec!["m2".to_owned()]);

    let in_vault = list_library(&pool, &CategoryFilter::Category { id: vault.id.clone() }, None)
        .await
        .unwrap();
    assert_eq!(ids(in_vault), vec!["m1".to_owned()]);
}

fn options(hidden: bool, locked: bool, color: Option<&str>) -> CategoryOptions {
    CategoryOptions {
        hidden,
        locked,
        is_default: false,
        skip_updates: false,
        sort_mode: CategorySort::Added,
        color: color.map(str::to_owned),
        icon: None,
    }
}

async fn backdate_entry(pool: &sqlx::SqlitePool) {
    sqlx::query(
        "UPDATE library_entry SET added_at = '2000-01-01T00:00:00Z'
          WHERE source_id = 'src' AND manga_id = 'm1'",
    )
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn sources_without_an_opt_in_are_not_refreshed() {
    let pool = open_in_memory().await.unwrap();
    cache_manga(&pool, "src", &sample_manga("src", "m1"))
        .await
        .unwrap();
    add_to_library(&pool, "src", "m1", None).await.unwrap();

    assert!(refreshed(&pool, &RefreshScope::All).await.is_empty());

    enable_source(&pool, "src").await;
    assert_eq!(refreshed(&pool, &RefreshScope::All).await, ["m1"]);
}

#[tokio::test]
async fn the_sweep_skips_hidden_and_locked_categories_but_named_scopes_do_not() {
    let pool = open_in_memory().await.unwrap();
    crate::library::lock::set_password(&pool, None, "hunter2")
        .await
        .unwrap();

    let hidden = create_category(&pool, "Hidden").await.unwrap().id;
    update_category_options(&pool, &hidden, &options(true, false, None))
        .await
        .unwrap();
    let locked = create_category(&pool, "Locked").await.unwrap().id;
    update_category_options(&pool, &locked, &options(false, true, None))
        .await
        .unwrap();
    let open = create_category(&pool, "Open").await.unwrap().id;

    entry_in(&pool, "in-hidden", &[&hidden, &open]).await;
    entry_in(&pool, "in-locked", &[&locked]).await;
    entry_in(&pool, "in-open", &[&open]).await;

    assert_eq!(refreshed(&pool, &RefreshScope::All).await, ["in-open"]);

    let by_category = RefreshScope::Category { id: locked.clone() };
    assert_eq!(refreshed(&pool, &by_category).await, ["in-locked"]);

    let by_entry = RefreshScope::Entries {
        entries: vec![EntryRef {
            source_id: "src".to_owned(),
            manga_id: "in-hidden".to_owned(),
        }],
    };
    assert_eq!(refreshed(&pool, &by_entry).await, ["in-hidden"]);
}

#[tokio::test]
async fn removing_clears_cached_chapters_so_a_re_add_seeds_quietly() {
    let pool = open_in_memory().await.unwrap();
    cache_manga(&pool, "src", &sample_manga("src", "m1"))
        .await
        .unwrap();
    add_to_library(&pool, "src", "m1", None).await.unwrap();
    backdate_entry(&pool).await;

    sync_chapters(&pool, "src", "m1", &[sample_chapter("c1", 1.0)])
        .await
        .unwrap();

    remove_from_library(&pool, "src", "m1").await.unwrap();
    assert!(cached_chapter_ids(&pool).await.is_empty());

    add_to_library(&pool, "src", "m1", None).await.unwrap();
    let added = sync_chapters(
        &pool,
        "src",
        "m1",
        &[sample_chapter("c1", 1.0), sample_chapter("c2", 2.0)],
    )
    .await
    .unwrap();

    assert_eq!(added, 0);
    assert_eq!(cached_chapter_ids(&pool).await, ["c1", "c2"]);
    assert!(library_updates(&pool, 30).await.unwrap().is_empty());
}

#[tokio::test]
async fn re_adding_an_entry_does_not_restore_the_default_category() {
    let pool = open_in_memory().await.unwrap();
    cache_manga(&pool, "src", &sample_manga("src", "m1"))
        .await
        .unwrap();

    let default = create_category(&pool, "Default").await.unwrap();
    update_category_options(
        &pool,
        &default.id,
        &CategoryOptions {
            is_default: true,
            ..options(false, false, None)
        },
    )
    .await
    .unwrap();

    add_to_library(&pool, "src", "m1", None).await.unwrap();
    assert_eq!(
        categories_for_entry(&pool, "src", "m1").await.unwrap(),
        vec![default.id.clone()]
    );

    set_entry_categories(&pool, "src", "m1", &[]).await.unwrap();
    add_to_library(&pool, "src", "m1", None).await.unwrap();
    add_manga_to_library(&pool, "src", &sample_manga("src", "m1"), None)
        .await
        .unwrap();
    add_listing_to_library(
        &pool,
        "src",
        &MangaSimple {
            id: "m1".to_owned(),
            title: "Test Manga".to_owned(),
            description: None,
            cover_url: "https://example.com/c.jpg".to_owned(),
        },
    )
    .await
    .unwrap();

    assert!(
        categories_for_entry(&pool, "src", "m1")
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn sync_chapters_upserts_changed_metadata() {
    let pool = open_in_memory().await.unwrap();
    cache_manga(&pool, "src", &sample_manga("src", "m1"))
        .await
        .unwrap();
    add_to_library(&pool, "src", "m1", None).await.unwrap();
    backdate_entry(&pool).await;

    sync_chapters(&pool, "src", "m1", &[sample_chapter("c1", 1.0)])
        .await
        .unwrap();

    let mut renamed = sample_chapter("c1", 1.5);
    renamed.title = "Renamed".to_owned();
    let added = sync_chapters(&pool, "src", "m1", &[renamed]).await.unwrap();
    assert_eq!(added, 0);

    let (title, number): (String, f64) = sqlx::query_as(
        "SELECT title, number FROM cached_chapter
          WHERE source_id = 'src' AND manga_id = 'm1' AND chapter_id = 'c1'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(title, "Renamed");
    assert_eq!(number, 1.5);
    assert!(library_updates(&pool, 30).await.unwrap().is_empty());
}

#[tokio::test]
async fn sync_chapters_for_a_removed_entry_leaves_nothing_behind() {
    let pool = open_in_memory().await.unwrap();
    cache_manga(&pool, "src", &sample_manga("src", "m1"))
        .await
        .unwrap();
    add_to_library(&pool, "src", "m1", None).await.unwrap();

    remove_from_library(&pool, "src", "m1").await.unwrap();
    let added = sync_chapters(&pool, "src", "m1", &[sample_chapter("c1", 1.0)])
        .await
        .unwrap();

    assert_eq!(added, 0);
    assert!(cached_chapter_ids(&pool).await.is_empty());
}

#[tokio::test]
async fn sync_chapters_rolls_back_when_the_entry_vanishes_mid_sync() {
    let pool = open_in_memory().await.unwrap();
    cache_manga(&pool, "src", &sample_manga("src", "m1"))
        .await
        .unwrap();
    add_to_library(&pool, "src", "m1", None).await.unwrap();

    sqlx::query(
        "CREATE TRIGGER drop_entry AFTER INSERT ON cached_chapter
         BEGIN
             DELETE FROM library_entry
              WHERE source_id = NEW.source_id AND manga_id = NEW.manga_id;
         END",
    )
    .execute(&pool)
    .await
    .unwrap();

    let added = sync_chapters(&pool, "src", "m1", &[sample_chapter("c1", 1.0)])
        .await
        .unwrap();

    assert_eq!(added, 0);
    assert!(cached_chapter_ids(&pool).await.is_empty());
    assert!(is_in_library(&pool, "src", "m1").await.unwrap());
}

#[tokio::test]
async fn locking_needs_a_password_first() {
    let pool = open_in_memory().await.unwrap();
    let category = create_category(&pool, "Vault").await.unwrap();

    let err = update_category_options(&pool, &category.id, &options(false, true, None))
        .await
        .unwrap_err();
    assert!(matches!(err, ServiceError::LibraryLockNotSet));
    assert!(list_categories(&pool).await.unwrap().iter().all(|c| !c.locked));

    crate::library::lock::set_password(&pool, None, "hunter2")
        .await
        .unwrap();
    update_category_options(&pool, &category.id, &options(false, true, None))
        .await
        .unwrap();
    assert!(list_categories(&pool).await.unwrap()[0].locked);
}

#[tokio::test]
async fn category_colors_are_sanitized() {
    let pool = open_in_memory().await.unwrap();
    let category = create_category(&pool, "Shelf").await.unwrap();

    let color_after = |color: &'static str| {
        let pool = pool.clone();
        let id = category.id.clone();
        async move {
            update_category_options(&pool, &id, &options(false, false, Some(color)))
                .await
                .unwrap();
            list_categories(&pool).await.unwrap()[0].color.clone()
        }
    };

    assert_eq!(color_after(" #a1B2c3 ").await.as_deref(), Some("#a1B2c3"));
    assert_eq!(color_after("#fff").await.as_deref(), Some("#fff"));
    assert_eq!(color_after("rebeccapurple").await.as_deref(), Some("rebeccapurple"));
    assert_eq!(color_after("red; background: url(x)").await, None);
    assert_eq!(color_after("#12345").await, None);
    assert_eq!(color_after("#ggg").await, None);
    assert_eq!(color_after("   ").await, None);
    assert_eq!(color_after("abcdefghijklmnopqrstuvwxyz").await, None);
}
