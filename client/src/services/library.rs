use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_core::data::manga::MangaSimple;
use nomanga_dto::library::{
    Category, CategoryCount, CategoryFilter, CategoryOptions, EntryRef, LibraryItem,
    LibraryRefreshProgress, LibrarySearch, LibraryUpdate, RefreshFailure, RefreshScope,
    RefreshSummary,
};
use serde_json::json;

use crate::services::ipc;

const UPDATES_LIMIT: u32 = 30;

/// Whether a category write can also have changed which entries the list holds.
#[derive(Clone, Copy, PartialEq)]
enum Touches {
    Categories,
    Entries,
}

#[derive(Clone, Copy)]
pub struct Library {
    pub items: RwSignal<Option<Vec<LibraryItem>>>,
    pub categories: RwSignal<Option<Vec<Category>>>,
    pub updates: RwSignal<Option<Vec<LibraryUpdate>>>,
    pub filter: RwSignal<CategoryFilter>,
    pub search: RwSignal<Option<LibrarySearch>>,
    /// A locked category must not be fetched at all, so its titles never reach
    /// the page before the password does.
    pub locked: RwSignal<bool>,
    /// Numbers the list fetches, so only the newest one's answer is kept.
    list_request: StoredValue<u64>,
    pub refreshing: RwSignal<bool>,
    pub progress: RwSignal<Option<LibraryRefreshProgress>>,
    /// What the last run could not check. Kept until the next run replaces it,
    /// so the dialog can still show it after the toast has gone.
    pub failures: RwSignal<Vec<RefreshFailure>>,
    pub error: RwSignal<Option<String>>,
    pub notice: RwSignal<Option<String>>,
}

impl Library {
    pub fn provide() -> Self {
        let library = Self {
            items: RwSignal::new(None),
            categories: RwSignal::new(None),
            updates: RwSignal::new(None),
            filter: RwSignal::new(CategoryFilter::All),
            search: RwSignal::new(None),
            locked: RwSignal::new(false),
            list_request: StoredValue::new(0),
            refreshing: RwSignal::new(false),
            progress: RwSignal::new(None),
            failures: RwSignal::new(Vec::new()),
            error: RwSignal::new(None),
            notice: RwSignal::new(None),
        };

        library.watch_progress();

        provide_context(library);
        library
    }

    pub fn expect() -> Self {
        expect_context::<Self>()
    }

    /// The list is keyed by filter and search, so a change to either refetches.
    /// An `Effect` rather than a call at each mutation site: every screen that
    /// narrows the library goes through these two signals.
    pub fn track_query(&self) {
        let library = *self;
        Effect::new(move |_| {
            let filter = library.filter.get();
            let search = library.search.get();

            if library.locked.get() {
                library.next_list_request();

                if library.items.with_untracked(Option::is_some) {
                    library.items.set(None);
                }
                return;
            }

            library.load_list(filter, search);
        });
    }

    fn next_list_request(&self) -> u64 {
        self.list_request.update_value(|request| *request += 1);
        self.list_request.get_value()
    }

    fn load_list(&self, filter: CategoryFilter, search: Option<LibrarySearch>) {
        let library = *self;
        let request = library.next_list_request();

        spawn_local(async move {
            let args = json!({ "filter": filter, "search": search });
            let result = ipc::call::<Vec<LibraryItem>>("list_library", args).await;

            if library.list_request.get_value() != request || library.locked.get_untracked() {
                return;
            }

            match result {
                Ok(items) => library.items.set(Some(items)),
                Err(err) => library.error.set(Some(err)),
            }
        });
    }

    /// Refetches the list under whatever filter and search are current. Every
    /// mutation ends here, which is this store's answer to `invalidateQueries`.
    pub fn refresh_list(&self) {
        if self.locked.get_untracked() {
            return;
        }

        self.load_list(self.filter.get_untracked(), self.search.get_untracked());
    }

    pub fn ensure_loaded(&self) {
        if self.categories.get_untracked().is_none() {
            self.refresh_categories();
        }
    }

    pub fn refresh_categories(&self) {
        let library = *self;
        spawn_local(async move {
            match ipc::call::<Vec<Category>>("list_categories", json!({})).await {
                Ok(rows) => library.categories.set(Some(rows)),
                Err(err) => library.error.set(Some(err)),
            }
        });
    }

    pub fn refresh_updates(&self) {
        let library = *self;
        spawn_local(async move {
            let args = json!({ "limit": UPDATES_LIMIT });
            match ipc::call::<Vec<LibraryUpdate>>("library_updates", args).await {
                Ok(rows) => library.updates.set(Some(rows)),
                Err(err) => library.error.set(Some(err)),
            }
        });
    }

    pub fn clear_updates(&self) {
        let library = *self;
        spawn_local(async move {
            match ipc::call_unit("clear_library_updates", json!({})).await {
                Ok(()) => library.refresh_updates(),
                Err(err) => library.error.set(Some(err)),
            }
        });
    }

    pub fn mark_chapters_read(
        &self,
        source_id: String,
        manga_id: String,
        chapter_ids: Vec<String>,
    ) {
        let library = *self;
        spawn_local(async move {
            let args = json!({
                "sourceId": source_id,
                "mangaId": manga_id,
                "chapterIds": chapter_ids,
            });
            match ipc::call_unit("mark_chapters_read", args).await {
                Ok(()) => library.refresh_updates(),
                Err(err) => library.error.set(Some(err)),
            }
        });
    }

    // Membership ------------------------------------------------------------

    pub fn add(&self, source_id: String, manga_id: String, total_chapters: Option<i32>) {
        let library = *self;
        spawn_local(async move {
            let args = json!({
                "sourceId": source_id,
                "mangaId": manga_id,
                "totalChapters": total_chapters,
            });

            if let Err(err) = ipc::call_unit("add_to_library", args).await {
                library.error.set(Some(err));
                return;
            }

            // Best effort: a source that is down or rate limited just leaves
            // the count to the next refresh run.
            if total_chapters.is_none() {
                let args = json!({ "sourceId": source_id, "mangaId": manga_id });
                let _ = ipc::call::<u32>("cache_entry_chapters", args).await;
            }

            library.refresh_list();
        });
    }

    /// The browse screens only ever hold a listing card, which carries less
    /// than a full `Manga` -- enough to save, and the refresh run fills in the
    /// rest.
    pub fn add_listing(&self, source_id: String, item: MangaSimple) {
        let library = *self;
        spawn_local(async move {
            let manga_id = item.id.clone();
            let args = json!({ "sourceId": source_id, "item": item });

            if let Err(err) = ipc::call_unit("add_listing_to_library", args).await {
                library.error.set(Some(err));
                return;
            }

            let args = json!({ "sourceId": source_id, "mangaId": manga_id });
            let _ = ipc::call::<u32>("cache_entry_chapters", args).await;

            library.refresh_list();
        });
    }

    /// Saving and filing in one go, for a category picked on an entry that is
    /// not saved yet. Sequential, because the assignment hangs off the
    /// membership row: fired side by side, the category write can land first
    /// and find nothing to file. `on_error` runs only when the save itself
    /// failed, so the caller can roll back what it showed optimistically.
    pub fn add_listing_with_categories(
        &self,
        source_id: String,
        item: MangaSimple,
        category_ids: Vec<String>,
        on_error: Option<Callback<()>>,
    ) {
        let library = *self;
        spawn_local(async move {
            let manga_id = item.id.clone();
            let args = json!({ "sourceId": source_id, "item": item });

            if let Err(err) = ipc::call_unit("add_listing_to_library", args).await {
                library.error.set(Some(err));
                if let Some(on_error) = on_error {
                    on_error.run(());
                }
                return;
            }

            // The entry is saved by now whatever happens here, so a failed
            // filing is reported but not rolled back.
            if let Err(err) = set_entry_categories_now(&source_id, &manga_id, &category_ids).await {
                library.error.set(Some(err));
            }

            let args = json!({ "sourceId": source_id, "mangaId": manga_id });
            let _ = ipc::call::<u32>("cache_entry_chapters", args).await;

            library.refresh_list();
            library.refresh_categories();
        });
    }

    pub fn remove(&self, source_id: String, manga_id: String) {
        let library = *self;
        spawn_local(async move {
            let args = json!({ "sourceId": source_id, "mangaId": manga_id });
            match ipc::call_unit("remove_from_library", args).await {
                Ok(()) => library.refresh_list(),
                Err(err) => library.error.set(Some(err)),
            }
        });
    }

    pub fn bulk_remove(&self, entries: Vec<EntryRef>) {
        let library = *self;
        spawn_local(async move {
            for entry in entries {
                let args = json!({
                    "sourceId": entry.source_id,
                    "mangaId": entry.manga_id,
                });

                if let Err(err) = ipc::call_unit("remove_from_library", args).await {
                    library.error.set(Some(err));
                    break;
                }
            }

            library.refresh_list();
            library.refresh_categories();
        });
    }

    // Categories ------------------------------------------------------------

    pub fn create_category(&self, name: String) {
        let library = *self;
        spawn_local(async move {
            match ipc::call::<Category>("create_category", json!({ "name": name })).await {
                Ok(_) => library.settle_categories(Touches::Categories),
                Err(err) => library.error.set(Some(err)),
            }
        });
    }

    pub fn rename_category(&self, category_id: String, name: String) {
        let args = json!({ "categoryId": category_id, "name": name });
        self.mutate_category("rename_category", args, Touches::Categories);
    }

    pub fn update_category_options(&self, category_id: String, options: CategoryOptions) {
        let args = json!({ "categoryId": category_id, "options": options });
        self.mutate_category("update_category_options", args, Touches::Categories);
    }

    pub fn delete_category(&self, category_id: String) {
        let args = json!({ "categoryId": category_id });
        self.mutate_category("delete_category", args, Touches::Entries);
    }

    pub fn reorder_categories(&self, category_ids: Vec<String>) {
        let args = json!({ "categoryIds": category_ids });
        self.mutate_category("reorder_categories", args, Touches::Categories);
    }

    pub fn set_entry_categories(
        &self,
        source_id: String,
        manga_id: String,
        category_ids: Vec<String>,
    ) {
        let args = json!({
            "sourceId": source_id,
            "mangaId": manga_id,
            "categoryIds": category_ids,
        });
        self.mutate_category("set_entry_categories", args, Touches::Entries);
    }

    pub fn bulk_update_categories(
        &self,
        entries: Vec<EntryRef>,
        add: Vec<String>,
        remove: Vec<String>,
    ) {
        let args = json!({ "entries": entries, "add": add, "remove": remove });
        self.mutate_category("bulk_update_categories", args, Touches::Entries);
    }

    fn mutate_category(&self, cmd: &'static str, args: serde_json::Value, touches: Touches) {
        let library = *self;
        spawn_local(async move {
            match ipc::call_unit(cmd, args).await {
                Ok(()) => library.settle_categories(touches),
                Err(err) => library.error.set(Some(err)),
            }
        });
    }

    /// The React hook invalidated the whole `library` key after any category
    /// write. Refetching the entries as well is only right when the write could
    /// have changed which entries there are: renaming a category, recolouring
    /// it, locking it or reordering the tabs cannot, and on a large category
    /// that refetch is the whole list for nothing.
    fn settle_categories(&self, touches: Touches) {
        self.refresh_categories();

        if touches == Touches::Entries {
            self.refresh_list();
        }
    }

    // Refresh ---------------------------------------------------------------

    /// A run reports progress whether this screen started it or the background
    /// loop did, so the subscription is for the life of the page.
    fn watch_progress(&self) {
        let library = *self;
        ipc::listen("library-refresh-progress", move |payload| {
            let Ok(progress) = serde_json::from_value::<LibraryRefreshProgress>(payload) else {
                return;
            };

            let running = progress.total > 0 && progress.done < progress.total;
            library.progress.set(running.then_some(progress.clone()));

            // A finished run — including a background check — may have added
            // chapters the list is showing counts for.
            if progress.total > 0 && progress.done >= progress.total {
                library.refresh_list();
                library.refresh_updates();
            }
        });
    }

    pub fn percent(&self) -> Signal<u32> {
        let progress = self.progress;
        Signal::derive(move || {
            progress.with(|p| match p {
                Some(p) if p.total > 0 => (p.done * 100) / p.total,
                _ => 0,
            })
        })
    }

    /// `silent` is the throttled auto-check on launch, which shouldn't announce
    /// itself; an explicit refresh reports its result.
    pub fn refresh(&self, scope: RefreshScope, force: bool, silent: bool) {
        if self.refreshing.get_untracked() {
            return;
        }

        let library = *self;
        library.refreshing.set(true);

        spawn_local(async move {
            let args = json!({ "scope": scope, "force": force });
            let result = ipc::call::<RefreshSummary>("refresh_library", args).await;

            match result {
                Ok(summary) => {
                    library.failures.set(summary.failed.clone());

                    if !silent {
                        library.notice.set(Some(describe(&summary)));
                    }
                }
                Err(err) if !silent => library.error.set(Some(err)),
                Err(_) => {}
            }

            library.refreshing.set(false);
            library.progress.set(None);
            library.refresh_list();
            library.refresh_updates();
        });
    }

    /// Fire-and-forget rather than tracked: it only raises a flag, and the run
    /// it stops is what reports the outcome. Deliberately not scoped to a run
    /// started here — the background loop shares the flag, so Stop ends
    /// whichever run is actually on screen.
    pub fn cancel_refresh(&self) {
        spawn_local(async move {
            let _ = ipc::call_unit("cancel_library_refresh", json!({})).await;
        });
    }
}

/// Reported as partial rather than as a success or a failure: the series that
/// did finish are checked and saved, and the rest kept their old
/// `last_checked_at`, so the next run picks them up.
fn describe(summary: &RefreshSummary) -> String {
    let outcome = if summary.cancelled {
        if summary.checked > 0 {
            format!("Stopped after {} series", summary.checked)
        } else {
            "Update check stopped".to_owned()
        }
    } else if summary.new_chapters == 0 {
        "No new chapters".to_owned()
    } else {
        let plural = if summary.new_chapters == 1 { "" } else { "s" };
        format!(
            "{} new chapter{plural} across {} series",
            summary.new_chapters, summary.checked
        )
    };

    // Named in the same breath as the result. A run that quietly skipped a
    // tenth of the library reads as a clean "no new chapters" otherwise.
    if summary.failed.is_empty() {
        return outcome;
    }

    format!("{outcome} \u{b7} {} failed", summary.failed.len())
}

/// Not part of the store: the count is per-selection and short-lived, so it is
/// fetched by whatever dialog is showing it rather than cached.
pub async fn bulk_category_counts(entries: Vec<EntryRef>) -> Result<Vec<CategoryCount>, String> {
    if entries.is_empty() {
        return Ok(Vec::new());
    }

    ipc::call("bulk_category_counts", json!({ "entries": entries })).await
}

pub async fn categories_for_entry(source_id: &str, manga_id: &str) -> Result<Vec<String>, String> {
    let args = json!({ "sourceId": source_id, "mangaId": manga_id });
    ipc::call("categories_for_entry", args).await
}

/// The awaitable form of `Library::set_entry_categories`, for a caller that
/// has to order it after another write.
pub async fn set_entry_categories_now(
    source_id: &str,
    manga_id: &str,
    category_ids: &[String],
) -> Result<(), String> {
    let args = json!({
        "sourceId": source_id,
        "mangaId": manga_id,
        "categoryIds": category_ids,
    });
    ipc::call_unit("set_entry_categories", args).await
}

pub async fn is_in_library(source_id: &str, manga_id: &str) -> Result<bool, String> {
    let args = json!({ "sourceId": source_id, "mangaId": manga_id });
    ipc::call("is_in_library", args).await
}

pub async fn verify_library_password(password: &str) -> Result<bool, String> {
    ipc::call("verify_library_password", json!({ "password": password })).await
}

pub async fn set_library_password(current: Option<&str>, password: &str) -> Result<(), String> {
    let args = json!({ "current": current, "password": password });
    ipc::call_unit("set_library_password", args).await
}

/// A one-off read that does not touch the store — the library route uses it to
/// decide whether an Uncategorized tab is worth showing.
pub async fn list_library(
    filter: CategoryFilter,
    search: Option<LibrarySearch>,
) -> Result<Vec<LibraryItem>, String> {
    ipc::call(
        "list_library",
        json!({ "filter": filter, "search": search }),
    )
    .await
}
