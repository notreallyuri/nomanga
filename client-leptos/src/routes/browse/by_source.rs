use leptos::prelude::*;
use leptos_router::NavigateOptions;
use leptos_router::hooks::{use_navigate, use_params_map, use_query_map};
use nomanga_core::extension::filter::FilterValue;
use phosphor_leptos::{Icon, IconWeight, MAGNIFYING_GLASS, PUSH_PIN, X};
use std::time::Duration;

use crate::components::browse::{
    FilterSheet, HomepageSections, RefreshButton, SearchResults, SectionView,
};
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::input::Input;
use crate::components::nc::tooltip::*;
use crate::routes::paths::{browse_source_path, encode_segment};
use crate::services::browse::{BrowseSource, PagedList};
use crate::services::settings::{MAX_PINNED_SOURCES, SettingsStore};

const SEARCH_DEBOUNCE_MS: u64 = 300;

#[component]
pub fn BrowseSourcePage() -> impl IntoView {
    let params = use_params_map();

    // Keyed on the route param so switching sources tears the old screen down
    // instead of showing one source's homepage under another's name.
    let source_id = Signal::derive(move || params.with(|p| p.get("source_id").unwrap_or_default()));

    view! {
        {move || {
            let source_id = source_id.get();
            view! { <Screen source_id=source_id /> }
        }}
    }
}

fn read_filters(raw: &str) -> Vec<FilterValue> {
    serde_json::from_str(raw).unwrap_or_default()
}

/// The query string with `key` set to `value`, or dropped for `None`. Built by
/// hand because the router's `ParamsMap::insert` appends rather than replaces,
/// and both it and `replace` unescape the already-decoded value a second time,
/// which mangles a literal `%20` or a filter JSON's escapes.
fn patch_query(existing: Vec<(String, String)>, key: &str, value: Option<String>) -> String {
    let mut pairs: Vec<(String, String)> = Vec::with_capacity(existing.len() + 1);

    for (k, v) in existing {
        if k == key {
            continue;
        }

        match pairs.iter_mut().find(|(seen, _)| *seen == k) {
            Some(pair) => pair.1 = v,
            None => pairs.push((k, v)),
        }
    }

    if let Some(value) = value {
        pairs.push((key.to_owned(), value));
    }

    if pairs.is_empty() {
        return String::new();
    }

    let joined = pairs
        .iter()
        .map(|(k, v)| format!("{}={}", encode_segment(k), encode_segment(v)))
        .collect::<Vec<_>>()
        .join("&");

    format!("?{joined}")
}

/// `q`, `filters` and `section` live in the URL rather than in component state:
/// the manga page pops back here expecting the exact list it left.
#[component]
fn Screen(source_id: String) -> impl IntoView {
    let browse = BrowseSource::load(source_id.clone());
    let source_id = StoredValue::new(source_id);

    let query = use_query_map();
    let navigate = StoredValue::new(use_navigate());

    // Memos, not derived signals: they are what the paged lists are rebuilt
    // from, and a derived signal recomputes on every read.
    let term = Memo::new(move |_| query.with(|q| q.get("q").unwrap_or_default()));
    let filters_raw = Memo::new(move |_| query.with(|q| q.get("filters").unwrap_or_default()));
    let section = Memo::new(move |_| query.with(|q| q.get("section")));

    let filters = Signal::derive(move || read_filters(&filters_raw.get()));
    let searching = Memo::new(move |_| {
        !term.get().trim().is_empty() || !read_filters(&filters_raw.get()).is_empty()
    });

    // Replaces rather than pushes: typing a query should not fill the back
    // stack with every keystroke's worth of it.
    let patch = move |key: &'static str, value: Option<String>| {
        let existing = query
            .get_untracked()
            .into_iter()
            .map(|(key, value)| (key.into_owned(), value))
            .collect();
        let search = patch_query(existing, key, value);

        navigate.with_value(|navigate| {
            navigate(
                &format!(
                    "{}{search}",
                    source_id.with_value(|id| browse_source_path(id)),
                ),
                NavigateOptions {
                    replace: true,
                    scroll: false,
                    ..Default::default()
                },
            )
        });
    };

    let draft = RwSignal::new(term.get_untracked());

    Effect::new(move |_| draft.set(term.get()));

    // The URL is the source of truth, so the debounce writes to it and the box
    // follows back around. A timer that fires after the viewer typed on would
    // write what it was holding, so it checks that it still speaks for the box.
    Effect::new(move |_| {
        let typed = draft.get();

        if typed == term.get_untracked() {
            return;
        }

        let timer = set_timeout_with_handle(
            move || {
                let (Some(current_draft), Some(current_term)) =
                    (draft.try_get_untracked(), term.try_get_untracked())
                else {
                    return;
                };

                if current_draft != typed || current_term == typed {
                    return;
                }

                patch("q", (!typed.is_empty()).then_some(typed));
            },
            Duration::from_millis(SEARCH_DEBOUNCE_MS),
        );

        // A newer keystroke or leaving the screen retires the pending write.
        if let Ok(handle) = timer {
            on_cleanup(move || handle.clear());
        }
    });

    // A new query is a new list rather than a reset of the old one, so the
    // paged state is rebuilt whenever what it stands for changes.
    let results = RwSignal::new(None::<PagedList>);

    Effect::new(move |_| {
        browse.generation.track();

        if !searching.get() {
            results.set(None);
            return;
        }

        results.set(Some(PagedList::search(
            source_id.get_value(),
            term.get(),
            read_filters(&filters_raw.get()),
        )));
    });

    let opened_section = RwSignal::new(None::<(String, PagedList)>);

    Effect::new(move |_| {
        browse.generation.track();

        opened_section.set(
            section
                .get()
                .map(|id| (id.clone(), PagedList::section(source_id.get_value(), id))),
        );
    });

    let busy = Signal::derive(move || {
        browse.loading.get() || results.get().is_some_and(|list| list.loading.get())
    });

    view! {
        <Show
            when=move || section.get().is_some()
            fallback=move || {
                view! {
                    <div class="h-full overflow-y-auto">
                        <div class="sticky top-0 z-10 bg-background/95 px-6 pt-6 pb-4 backdrop-blur">
                            <div class="flex gap-2">
                                <div class="relative flex-1">
                                    <span class="-translate-y-1/2 absolute top-1/2 left-3 text-muted-foreground">
                                        <Icon icon=MAGNIFYING_GLASS size="16px" />
                                    </span>

                                    <Input
                                        class="pl-9"
                                        model=draft
                                        attr:placeholder="Search this source…"
                                    />

                                    <Show when=move || !draft.get().is_empty()>
                                        <button
                                            type="button"
                                            aria-label="Clear search"
                                            class="-translate-y-1/2 absolute top-1/2 right-3 text-muted-foreground hover:text-foreground"
                                            on:click=move |_| draft.set(String::new())
                                        >
                                            <Icon icon=X size="14px" />
                                        </button>
                                    </Show>
                                </div>

                                <FilterSheet
                                    browse=browse
                                    filters=filters
                                    on_change=Callback::new(move |next: Vec<FilterValue>| {
                                        let encoded = (!next.is_empty())
                                            .then(|| serde_json::to_string(&next).ok())
                                            .flatten();
                                        patch("filters", encoded);
                                    })
                                />

                                <RefreshButton
                                    busy=busy
                                    on_refresh=Callback::new(move |_| browse.refresh())
                                />

                                <PinButton source_id=source_id.get_value() />
                            </div>
                        </div>

                        <div class="px-6 pb-6">
                            <Show
                                when=move || searching.get()
                                fallback=move || {
                                    view! {
                                        <HomepageSections
                                            browse=browse
                                            on_open_section=Callback::new(move |id: String| {
                                                patch("section", Some(id))
                                            })
                                        />
                                    }
                                }
                            >
                                {move || {
                                    results
                                        .get()
                                        .map(|list| {
                                            view! {
                                                <SearchResults
                                                    source_id=source_id.get_value()
                                                    list=list
                                                    query=term.get()
                                                />
                                            }
                                        })
                                }}
                            </Show>
                        </div>
                    </div>
                }
            }
        >
            <div class="h-full overflow-y-auto">
                {move || {
                    opened_section
                        .get()
                        .map(|(section_id, list)| {
                            view! {
                                <SectionView
                                    browse=browse
                                    section_id=section_id
                                    list=list
                                    on_back=Callback::new(move |_| patch("section", None))
                                />
                            }
                        })
                }}
            </div>
        </Show>
    }
}

#[component]
fn PinButton(source_id: String) -> impl IntoView {
    let store = SettingsStore::expect();
    let pinned_ids = store.pinned_sources();
    let id = StoredValue::new(source_id);

    let pinned = Signal::derive(move || pinned_ids.get().contains(&id.get_value()));
    let disabled =
        Signal::derive(move || !pinned.get() && pinned_ids.get().len() >= MAX_PINNED_SOURCES);
    let label = Signal::derive(move || {
        if pinned.get() {
            "Unpin from sidebar"
        } else {
            "Pin to sidebar"
        }
    });

    let toggle = Callback::new(move |_| {
        store.toggle_pin(&id.get_value());
    });

    view! {
        <Tooltip>
            <TooltipTrigger>
                <Show
                    when=move || pinned.get()
                    fallback=move || {
                        view! {
                            <Button
                                size=ButtonSize::Icon
                                variant=ButtonVariant::Outline
                                disabled=disabled
                                attr:aria-label=move || label.get()
                                attr:aria-pressed="false"
                                on_click=toggle
                            >
                                <Icon icon=PUSH_PIN />
                            </Button>
                        }
                    }
                >
                    <Button
                        size=ButtonSize::Icon
                        attr:aria-label=move || label.get()
                        attr:aria-pressed="true"
                        on_click=toggle
                    >
                        <Icon icon=PUSH_PIN weight=IconWeight::Fill />
                    </Button>
                </Show>
            </TooltipTrigger>
            <TooltipContent>{move || label.get()}</TooltipContent>
        </Tooltip>
    }
}

#[cfg(test)]
mod tests {
    use super::patch_query;

    fn pairs(raw: &[(&str, &str)]) -> Vec<(String, String)> {
        raw.iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn repeated_patches_replace_rather_than_append() {
        let first = patch_query(Vec::new(), "q", Some("one".into()));
        assert_eq!(first, "?q=one");

        let second = patch_query(pairs(&[("q", "one")]), "q", Some("two".into()));
        assert_eq!(second, "?q=two");
    }

    #[test]
    fn duplicate_keys_collapse_to_the_latest_value_in_place() {
        let out = patch_query(
            pairs(&[("q", "a"), ("section", "s1"), ("q", "b"), ("section", "s2")]),
            "filters",
            None,
        );
        assert_eq!(out, "?q=b&section=s2");
    }

    #[test]
    fn none_removes_the_key() {
        let out = patch_query(pairs(&[("q", "x"), ("section", "top")]), "section", None);
        assert_eq!(out, "?q=x");

        assert_eq!(patch_query(pairs(&[("q", "x")]), "q", None), "");
    }

    #[test]
    fn values_are_encoded_exactly_once() {
        let out = patch_query(Vec::new(), "q", Some(r#"a%20b & c=d "e" \f"#.into()));
        assert_eq!(out, "?q=a%2520b%20%26%20c%3Dd%20%22e%22%20%5Cf");
    }

    #[test]
    fn filter_json_survives_a_patch_of_another_key() {
        let json = r#"[{"id":"genre","value":"a\"b c"}]"#;
        let out = patch_query(pairs(&[("filters", json)]), "q", Some("x".into()));
        let encoded = super::encode_segment(json);

        assert_eq!(out, format!("?filters={encoded}&q=x"));
        assert!(!encoded.contains('"') && !encoded.contains(' '));
    }
}
