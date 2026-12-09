use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_core::data::homepage::Homepage;
use nomanga_core::data::manga::MangaSimple;
use nomanga_core::extension::filter::{Filter, FilterValue};
use nomanga_core::extension::query::MangaPage;
use serde_json::json;
use std::collections::HashMap;

use crate::services::ipc;

/// How long a homepage or a listing stands before it is asked for again. Every
/// one of these is a rate-limited call into the source, and a trip out to a
/// series and back must not spend another one. The refresh button is the way
/// past it.
const LISTING_FRESH_MS: f64 = 10.0 * 60.0 * 1000.0;

/// Filter declarations change with the extension, not with the day, so they sit
/// far longer -- the same hour the React client gave them.
const FILTERS_FRESH_MS: f64 = 60.0 * 60.0 * 1000.0;

/// Listings are the unbounded half: a session that searches all evening would
/// otherwise hold on to every page it ever scrolled.
const MAX_LISTINGS: usize = 24;

/// Separates the parts of a listing key. Not a character any source id, term or
/// section id can contain, so two different requests cannot collide on one key.
const SEP: char = '\u{1f}';

#[derive(Clone)]
struct Entry<T> {
    value: T,
    at: f64,
}

impl<T> Entry<T> {
    fn new(value: T) -> Self {
        Self {
            value,
            at: js_sys::Date::now(),
        }
    }

    fn fresh(&self, window: f64) -> bool {
        js_sys::Date::now() - self.at < window
    }
}

#[derive(Clone)]
struct Listing {
    items: Vec<MangaSimple>,
    page: u32,
    has_next: bool,
}

/// What the browse screens have already asked each source for, for the life of
/// the session. This is the client-side cache the React app got from its query
/// layer: without it, every walk back from a series re-spends the source's rate
/// limit on a homepage it already has.
#[derive(Clone, Copy)]
pub struct BrowseCache {
    homepages: StoredValue<HashMap<String, Entry<Homepage>>>,
    filters: StoredValue<HashMap<String, Entry<Vec<Filter>>>>,
    /// A vec rather than a map: insertion order is what says which listing to
    /// drop when the cap is reached.
    listings: StoredValue<Vec<(String, Entry<Listing>)>>,
}

impl BrowseCache {
    pub fn provide() -> Self {
        let cache = Self {
            homepages: StoredValue::new(HashMap::new()),
            filters: StoredValue::new(HashMap::new()),
            listings: StoredValue::new(Vec::new()),
        };

        provide_context(cache);
        cache
    }

    pub fn expect() -> Self {
        expect_context::<Self>()
    }

    fn homepage(&self, source_id: &str) -> Option<Homepage> {
        take_fresh(self.homepages, source_id, LISTING_FRESH_MS)
    }

    fn put_homepage(&self, source_id: &str, homepage: Homepage) {
        self.homepages.update_value(|map| {
            map.insert(source_id.to_owned(), Entry::new(homepage));
        });
    }

    fn declared_filters(&self, source_id: &str) -> Option<Vec<Filter>> {
        take_fresh(self.filters, source_id, FILTERS_FRESH_MS)
    }

    fn put_filters(&self, source_id: &str, filters: Vec<Filter>) {
        self.filters.update_value(|map| {
            map.insert(source_id.to_owned(), Entry::new(filters));
        });
    }

    fn listing(&self, key: &str) -> Option<Listing> {
        let mut found = None;

        self.listings.update_value(|entries| {
            let Some(index) = entries.iter().position(|(stored, _)| stored == key) else {
                return;
            };

            if entries[index].1.fresh(LISTING_FRESH_MS) {
                found = Some(entries[index].1.value.clone());
            } else {
                entries.remove(index);
            }
        });

        found
    }

    /// Keeps the first page's timestamp on an update, so a listing scrolled for
    /// an hour still expires an hour after it was first asked for.
    fn put_listing(&self, key: &str, listing: Listing) {
        self.listings.update_value(|entries| {
            if let Some((_, entry)) = entries.iter_mut().find(|(stored, _)| stored == key) {
                entry.value = listing;
                return;
            }

            entries.push((key.to_owned(), Entry::new(listing)));

            if entries.len() > MAX_LISTINGS {
                entries.remove(0);
            }
        });
    }

    /// Everything held for one source. The browse refresh calls this, and so
    /// does the deliberate "refresh filters" action in Settings, whose whole
    /// point is retiring a filter list that has gone stale.
    pub fn forget(&self, source_id: &str) {
        self.homepages.update_value(|map| {
            map.remove(source_id);
        });

        self.forget_filters(source_id);

        let prefix = format!("{source_id}{SEP}");
        self.listings
            .update_value(|entries| entries.retain(|(key, _)| !key.starts_with(&prefix)));
    }

    pub fn forget_filters(&self, source_id: &str) {
        self.filters.update_value(|map| {
            map.remove(source_id);
        });
    }
}

fn take_fresh<T: Clone + Send + Sync + 'static>(
    slot: StoredValue<HashMap<String, Entry<T>>>,
    key: &str,
    window: f64,
) -> Option<T> {
    let mut found = None;

    slot.update_value(|map| match map.get(key) {
        Some(entry) if entry.fresh(window) => found = Some(entry.value.clone()),
        Some(_) => {
            map.remove(key);
        }
        None => {}
    });

    found
}

/// One source's browse screen. Per-source and per-visit, so the route builds it
/// instead of `Bridge` -- nothing here outlives the page showing it.
#[derive(Clone, Copy)]
pub struct BrowseSource {
    source_id: StoredValue<String>,
    cache: BrowseCache,
    pub homepage: RwSignal<Option<Homepage>>,
    pub filters: RwSignal<Option<Vec<Filter>>>,
    pub loading: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    pub filters_error: RwSignal<Option<String>>,
    /// Bumped by `refresh`. The paged lists this screen owns are keyed on it,
    /// which is what stands in for invalidating a whole query prefix.
    pub generation: RwSignal<u32>,
}

impl BrowseSource {
    pub fn load(source_id: String) -> Self {
        let browse = Self {
            source_id: StoredValue::new(source_id),
            cache: BrowseCache::expect(),
            homepage: RwSignal::new(None),
            filters: RwSignal::new(None),
            loading: RwSignal::new(false),
            error: RwSignal::new(None),
            filters_error: RwSignal::new(None),
            generation: RwSignal::new(0),
        };

        browse.load_homepage();
        browse.load_filters();
        browse
    }

    pub fn id(&self) -> String {
        self.source_id.get_value()
    }

    /// The declared title for a section, for the screen that opens one on its
    /// own. Empty until the homepage answers, which is the only place a section
    /// carries a name.
    pub fn section_title(&self, section_id: String) -> Signal<String> {
        let homepage = self.homepage;

        Signal::derive(move || {
            homepage.with(|homepage| {
                homepage
                    .as_ref()
                    .and_then(|homepage| {
                        homepage
                            .sections
                            .iter()
                            .find(|section| section.id == section_id)
                            .map(|section| section.title.clone())
                    })
                    .unwrap_or_else(|| "Section".to_owned())
            })
        })
    }

    /// Everything this screen holds, asked for again -- the search results and
    /// the open section included, by way of the generation they are keyed on.
    /// Drops the cached copies first, which is what makes this the way past the
    /// freshness window rather than a no-op that re-reads it.
    pub fn refresh(&self) {
        self.cache.forget(&self.id());
        self.generation.update(|generation| *generation += 1);
        self.load_homepage();
        self.load_filters();
    }

    fn load_homepage(&self) {
        let browse = *self;
        let source_id = browse.id();

        if let Some(homepage) = browse.cache.homepage(&source_id) {
            browse.homepage.set(Some(homepage));
            browse.error.set(None);
            return;
        }

        browse.loading.set(true);
        spawn_local(async move {
            let args = json!({ "sourceId": source_id.clone() });
            match ipc::call::<Homepage>("source_homepage", args).await {
                Ok(homepage) => {
                    browse.cache.put_homepage(&source_id, homepage.clone());
                    browse.homepage.set(Some(homepage));
                    browse.error.set(None);
                }
                Err(err) => browse.error.set(Some(err)),
            }
            browse.loading.set(false);
        });
    }

    fn load_filters(&self) {
        let browse = *self;
        let source_id = browse.id();

        if let Some(filters) = browse.cache.declared_filters(&source_id) {
            browse.filters.set(Some(filters));
            browse.filters_error.set(None);
            return;
        }

        spawn_local(async move {
            let args = json!({ "sourceId": source_id.clone() });
            match ipc::call::<Vec<Filter>>("source_filters", args).await {
                Ok(filters) => {
                    browse.cache.put_filters(&source_id, filters.clone());
                    browse.filters.set(Some(filters));
                    browse.filters_error.set(None);
                }
                Err(err) => browse.filters_error.set(Some(err)),
            }
        });
    }
}

#[derive(Clone)]
enum Request {
    Search {
        source_id: String,
        term: String,
        filters: Vec<FilterValue>,
    },
    Section {
        source_id: String,
        section_id: String,
    },
}

impl Request {
    /// Prefixed with the source, so forgetting one source's cache is a prefix
    /// match rather than a walk of every stored request.
    fn key(&self) -> String {
        match self {
            Self::Search {
                source_id,
                term,
                filters,
            } => {
                let filters = serde_json::to_string(filters).unwrap_or_default();
                format!("{source_id}{SEP}search{SEP}{term}{SEP}{filters}")
            }
            Self::Section {
                source_id,
                section_id,
            } => format!("{source_id}{SEP}section{SEP}{section_id}"),
        }
    }

    fn call(&self, page: u32) -> (&'static str, serde_json::Value) {
        match self {
            Self::Search {
                source_id,
                term,
                filters,
            } => (
                "source_search",
                json!({
                    "sourceId": source_id,
                    "query": { "term": term, "page": page, "filters": filters },
                }),
            ),
            Self::Section {
                source_id,
                section_id,
            } => (
                "source_section",
                json!({
                    "sourceId": source_id,
                    "section": { "section_id": section_id, "page": page },
                }),
            ),
        }
    }
}

/// A listing paged to its end -- search results, or one homepage section opened
/// on its own. What it asks for is fixed at construction, so a new query means
/// a new list rather than a reset in place.
#[derive(Clone, Copy)]
pub struct PagedList {
    request: StoredValue<Request>,
    key: StoredValue<String>,
    cache: BrowseCache,
    pub items: RwSignal<Vec<MangaSimple>>,
    pub has_next: RwSignal<bool>,
    pub loading: RwSignal<bool>,
    pub settled: RwSignal<bool>,
    pub error: RwSignal<Option<String>>,
    page: RwSignal<u32>,
}

impl PagedList {
    pub fn search(source_id: String, term: String, filters: Vec<FilterValue>) -> Self {
        Self::start(Request::Search {
            source_id,
            term,
            filters,
        })
    }

    pub fn section(source_id: String, section_id: String) -> Self {
        Self::start(Request::Section {
            source_id,
            section_id,
        })
    }

    fn start(request: Request) -> Self {
        let list = Self {
            key: StoredValue::new(request.key()),
            request: StoredValue::new(request),
            cache: BrowseCache::expect(),
            items: RwSignal::new(Vec::new()),
            has_next: RwSignal::new(true),
            loading: RwSignal::new(false),
            settled: RwSignal::new(false),
            error: RwSignal::new(None),
            page: RwSignal::new(1),
        };

        // Restored whole, every page that was scrolled: coming back to a search
        // costs nothing, and lands on the same rows it was left on.
        if let Some(listing) = list.cache.listing(&list.key.get_value()) {
            list.items.set(listing.items);
            list.page.set(listing.page);
            list.has_next.set(listing.has_next);
            list.settled.set(true);
            return list;
        }

        list.load_more();
        list
    }

    /// The sentinel is armed only when there is a next page and nothing is
    /// already in flight, which is also what keeps a still-visible sentinel
    /// from firing twice for the same page.
    pub fn wants_more(&self) -> Signal<bool> {
        let has_next = self.has_next;
        let loading = self.loading;

        Signal::derive(move || has_next.get() && !loading.get())
    }

    /// A failure ends the list so the sentinel stops asking for a page that just
    /// failed. This is what puts it back in play -- the page counter never
    /// advanced, so it asks for the same one again.
    pub fn retry(&self) {
        if self.loading.get_untracked() {
            return;
        }

        self.error.set(None);
        self.has_next.set(true);
        self.load_more();
    }

    pub fn load_more(&self) {
        if self.loading.get_untracked() || !self.has_next.get_untracked() {
            return;
        }

        let list = *self;
        let page = list.page.get_untracked();
        let (cmd, args) = list.request.with_value(|request| request.call(page));

        let key = list.key.get_value();

        list.loading.set(true);
        spawn_local(async move {
            // The screen may be gone by the time the page lands, taking these
            // signals with it, so every write afterwards is a `try_`.
            match ipc::call::<MangaPage>(cmd, args).await {
                Ok(result) => {
                    if list
                        .items
                        .try_update(|items| items.extend(result.items))
                        .is_none()
                    {
                        return;
                    }
                    list.has_next.try_set(result.has_next);
                    list.page.try_set(page + 1);
                    list.error.try_set(None);

                    let Some(items) = list.items.try_get_untracked() else {
                        return;
                    };

                    list.cache.put_listing(
                        &key,
                        Listing {
                            items,
                            page: page + 1,
                            has_next: result.has_next,
                        },
                    );
                }
                Err(err) => {
                    // Ends the list rather than letting the sentinel ask for the
                    // page that just failed on every scroll.
                    list.has_next.try_set(false);
                    list.error.try_set(Some(err));
                }
            }

            list.loading.try_set(false);
            list.settled.try_set(true);
        });
    }
}
