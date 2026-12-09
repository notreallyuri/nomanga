use leptos::prelude::*;
use leptos_router::NavigateOptions;
use leptos_router::hooks::{use_navigate, use_query_map};
use nomanga_dto::extension::SourceWithPreference;
use phosphor_leptos::{Icon, MAGNIFYING_GLASS, PLUGS, WARNING, X};

use crate::components::brand::SketchRule;
use crate::components::browse::{GlobalSearch, SourceGrid, apply_source_order};
use crate::components::nc::input::Input;
use crate::components::nc::skeleton::Skeleton;
use crate::routes::paths::encode_segment;
use crate::services::settings::SettingsStore;
use crate::services::sources::Sources;

pub mod by_source;

#[component]
pub fn BrowseIndex() -> impl IntoView {
    let sources = Sources::expect();
    let store = SettingsStore::expect();
    sources.ensure_loaded();

    let query = use_query_map();
    let term = Memo::new(move |_| query.with(|q| q.get("q").unwrap_or_default()));

    let navigate = StoredValue::new(use_navigate());

    // Replace rather than push: the term is already in the URL, so a back press
    // should leave Browse the way it does from any other page here, not walk
    // backwards through the searches made along the way.
    let search = move |next: String| {
        let path = if next.is_empty() {
            "/browse".to_owned()
        } else {
            format!("/browse?q={}", encode_segment(&next))
        };

        navigate.with_value(|navigate| {
            navigate(
                &path,
                NavigateOptions {
                    replace: true,
                    scroll: false,
                    ..Default::default()
                },
            )
        });
    };

    // `hide_from_search` is the opt-out for a source the user wants browsable
    // without it answering every cross-source query -- the adult sources it was
    // added for. Ordered the same way the grid is, so the rows arrive in the
    // arrangement the user set rather than a second, unrelated one.
    let searchable = Signal::derive(move || {
        let rows = sources.rows.get().unwrap_or_default();
        let enabled = rows
            .into_iter()
            .filter(|row: &SourceWithPreference| {
                row.preference.enabled && !row.preference.hide_from_search
            })
            .collect::<Vec<_>>();

        apply_source_order(enabled, &store.source_order().get())
            .into_iter()
            .map(|row| row.info)
            .collect::<Vec<_>>()
    });

    view! {
        <div class="relative isolate h-full overflow-y-auto p-6">
            <div
                aria-hidden="true"
                class="bg-manga-tone pointer-events-none absolute inset-x-0 top-0 -z-10 h-44"
            />
            <div class="mb-4">
                <h1 class="font-heading font-semibold text-2xl">"Browse"</h1>
                <SketchRule />
            </div>

            {move || {
                if let Some(err) = sources.error.get() {
                    return view! { <p class="text-destructive">{err}</p> }.into_any();
                }

                let Some(rows) = sources.rows.get() else {
                    return view! {
                        <SearchAllBar term=term on_search=Callback::new(search) disabled=true />
                        <div class="grid grid-cols-[repeat(auto-fill,minmax(15rem,1fr))] gap-3">
                            {(0..6).map(|_| view! { <Skeleton class="h-[4.5rem]" /> }).collect_view()}
                        </div>
                    }
                        .into_any();
                };

                if rows.is_empty() {
                    return view! {
                        <EmptyState
                            title="No sources yet"
                            body="Install an extension from Settings → Extensions to start browsing."
                            extensions=true
                        />
                    }
                        .into_any();
                }

                if rows.iter().all(|row| !row.preference.enabled) {
                    return view! {
                        <EmptyState
                            title="All sources are disabled"
                            body="Enable at least one in Settings → Sources."
                            extensions=false
                        />
                    }
                        .into_any();
                }

                let searching = term.get();

                view! {
                    <SearchAllBar term=term on_search=Callback::new(search) />

                    <Show
                        when={
                            let searching = !searching.is_empty();
                            move || searching
                        }
                        fallback={
                            let rows = StoredValue::new(rows);
                            move || view! { <SourceGrid rows=rows.get_value() /> }
                        }
                    >
                        <GlobalSearch sources=searchable.get() term=term.get() />
                    </Show>
                }
                    .into_any()
            }}
        </div>
    }
}

/// Submitted rather than debounced: one keystroke here is one search per
/// enabled source, and every one of those is rate limited.
#[component]
fn SearchAllBar(
    #[prop(into)] term: Signal<String>,
    on_search: Callback<String>,
    #[prop(optional)] disabled: bool,
) -> impl IntoView {
    let draft = RwSignal::new(term.get_untracked());

    Effect::new(move |_| draft.set(term.get()));

    view! {
        <form
            class="relative mb-6"
            on:submit=move |ev: leptos::ev::SubmitEvent| {
                ev.prevent_default();
                on_search.run(draft.get_untracked().trim().to_owned());
            }
        >
            <span class="-translate-y-1/2 absolute top-1/2 left-3 text-muted-foreground">
                <Icon icon=MAGNIFYING_GLASS size="18px" />
            </span>

            <Input
                class="h-11 pr-10 pl-10"
                model=draft
                disabled=Signal::stored(disabled)
                attr:aria-label="Search all sources"
                attr:placeholder="Search across all sources…"
            />

            <Show when=move || !draft.get().is_empty() || !term.get().is_empty()>
                <button
                    type="button"
                    aria-label="Clear search"
                    class="-translate-y-1/2 absolute top-1/2 right-3 rounded-sm text-muted-foreground outline-none transition-colors hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
                    on:click=move |_| {
                        draft.set(String::new());
                        on_search.run(String::new());
                    }
                >
                    <Icon icon=X size="16px" />
                </button>
            </Show>
        </form>
    }
}

#[component]
fn EmptyState(title: &'static str, body: &'static str, extensions: bool) -> impl IntoView {
    view! {
        <div class="flex flex-col items-center justify-center gap-3 py-24 text-center">
            <span class="text-muted-foreground">
                {if extensions {
                    view! { <Icon icon=PLUGS size="40px" /> }
                } else {
                    view! { <Icon icon=WARNING size="40px" /> }
                }}
            </span>
            <div>
                <p class="font-medium">{title}</p>
                <p class="mt-1 text-muted-foreground text-sm">{body}</p>
            </div>
        </div>
    }
}
