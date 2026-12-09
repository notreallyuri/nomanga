pub mod browse_card;
pub mod filter_panel;
pub mod filter_sheet;
pub mod global_search;
pub mod homepage_sections;
pub mod in_view;
pub mod refresh_button;
pub mod scroll_row;
pub mod search_results;
pub mod searchable_select;
pub mod section_view;

pub use browse_card::BrowseCard;
pub use filter_sheet::FilterSheet;
pub use global_search::GlobalSearch;
pub use homepage_sections::HomepageSections;
pub use refresh_button::RefreshButton;
pub use scroll_row::ScrollRow;
pub use search_results::SearchResults;
pub use section_view::SectionView;

use leptos::prelude::*;
use nomanga_core::extension::source::SourceInfo;
use nomanga_dto::extension::{InstalledExtension, SourceWithPreference};
use phosphor_leptos::{ARROWS_DOWN_UP, CARET_RIGHT, Icon, IconWeight, PLUS, PUSH_PIN};

use crate::components::dnd::{Sortable, SortableHandle, SortableItem};
use crate::components::nc::badge::{Badge, BadgeVariant};
use crate::components::nc::button::{ButtonSize, ButtonVariant};
use crate::components::nc::dropdown_menu::*;
use crate::components::nc::tooltip::*;
use crate::components::settings::SettingsTabs;
use crate::components::settings::context::UISettingsContext;
use crate::components::source_icon::SourceIcon;
use crate::routes::paths::browse_source_path;
use crate::services::settings::{MAX_PINNED_SOURCES, SettingsStore};
use crate::services::sources::Sources;

/// Stored order first, then anything unlisted by name — so a source installed
/// later sorts into place instead of landing at the end.
pub fn apply_source_order(
    mut rows: Vec<SourceWithPreference>,
    order: &[String],
) -> Vec<SourceWithPreference> {
    let rank = |id: &str| order.iter().position(|listed| listed == id);

    rows.sort_by(|a, b| match (rank(&a.info.id), rank(&b.info.id)) {
        (Some(left), Some(right)) => left.cmp(&right),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.info.name.cmp(&b.info.name),
    });

    rows
}

fn merge_source_order(installed: &[String], visible: &[String]) -> Vec<String> {
    let mut next = visible.iter();

    installed
        .iter()
        .map(|id| {
            if visible.contains(id) {
                next.next().cloned().unwrap_or_else(|| id.clone())
            } else {
                id.clone()
            }
        })
        .collect()
}

fn by_extension(installed_ids: &[String], extensions: &[InstalledExtension]) -> Vec<String> {
    let mut sorted = extensions.to_vec();
    sorted.sort_by(|a, b| a.info.name.cmp(&b.info.name));

    let mut grouped: Vec<String> = Vec::new();
    for extension in sorted {
        let mut sources = extension.sources.clone();
        sources.sort_by(|a, b| a.name.cmp(&b.name));
        for source in sources {
            if installed_ids.contains(&source.id) {
                grouped.push(source.id);
            }
        }
    }

    let mut rest: Vec<String> = installed_ids
        .iter()
        .filter(|id| !grouped.contains(id))
        .cloned()
        .collect();

    grouped.append(&mut rest);
    grouped
}

#[component]
pub fn SourceGrid(rows: Vec<SourceWithPreference>) -> impl IntoView {
    let store = SettingsStore::expect();
    let sources = Sources::expect();
    let order = store.source_order();
    let rows = StoredValue::new(rows);

    let installed = Signal::derive(move || apply_source_order(rows.get_value(), &order.get()));
    let visible = Signal::derive(move || {
        installed
            .get()
            .into_iter()
            .filter(|row| row.preference.enabled)
            .collect::<Vec<_>>()
    });
    let hidden = Signal::derive(move || installed.get().len() - visible.get().len());

    let visible_ids = Signal::derive(move || {
        visible
            .get()
            .into_iter()
            .map(|r| r.info.id)
            .collect::<Vec<_>>()
    });

    let sortable = Sortable::new(
        visible_ids,
        Callback::new(move |order: Vec<String>| {
            let ids: Vec<String> = installed
                .get_untracked()
                .into_iter()
                .map(|row| row.info.id)
                .collect();
            store.set_source_order(merge_source_order(&ids, &order));
        }),
    );

    let shown = Signal::derive(move || {
        let rows = visible.get();
        sortable
            .order()
            .get()
            .iter()
            .filter_map(|id| rows.iter().find(|row| row.info.id == *id).cloned())
            .collect::<Vec<_>>()
    });

    let sort_by_name = move || {
        let mut rows = installed.get_untracked();
        rows.sort_by(|a, b| a.info.name.cmp(&b.info.name));
        store.set_source_order(rows.into_iter().map(|row| row.info.id).collect());
    };

    let group_by_extension = move || {
        let ids: Vec<String> = installed
            .get_untracked()
            .into_iter()
            .map(|row| row.info.id)
            .collect();
        let extensions = sources.extensions.get_untracked().unwrap_or_default();
        store.set_source_order(by_extension(&ids, &extensions));
    };

    view! {
        <div class="mb-3 flex items-baseline justify-between gap-4">
            <h2 class="font-medium font-mono text-muted-foreground text-xs italic">
                "Sources"
            </h2>

            <div class="flex items-baseline gap-3">
                <Show when=move || { hidden.get() > 0 }>
                    <p class="font-mono text-muted-foreground text-xs tabular-nums">
                        {move || format!("{} hidden", hidden.get())}
                    </p>
                </Show>

                <DropdownMenu>
                    <DropdownMenuTrigger size=ButtonSize::Sm variant=ButtonVariant::Ghost>
                        <Icon icon=ARROWS_DOWN_UP />
                        "Order"
                    </DropdownMenuTrigger>
                    <DropdownMenuPortal>
                        <DropdownMenuContent>
                            <DropdownMenuItem on_click=Callback::new(move |_| sort_by_name())>
                                "Sort A–Z"
                            </DropdownMenuItem>
                            <DropdownMenuItem on_click=Callback::new(move |_| group_by_extension())>
                                "Group by extension"
                            </DropdownMenuItem>
                            <DropdownMenuSeparator />
                            <DropdownMenuItem on_click=Callback::new(move |_| {
                                store.set_source_order(Vec::new())
                            })>"Reset to default"</DropdownMenuItem>
                        </DropdownMenuContent>
                    </DropdownMenuPortal>
                </DropdownMenu>
            </div>
        </div>

        <div class="grid grid-cols-[repeat(auto-fill,minmax(15rem,1fr))] gap-3">
            {move || {
                shown
                    .get()
                    .into_iter()
                    .map(|row| view! { <SourceCard info=row.info sortable=sortable /> })
                    .collect_view()
            }} <AddMoreCard />
        </div>
    }
}

#[component]
fn SourceCard(info: SourceInfo, sortable: Sortable) -> impl IntoView {
    let navigate = leptos_router::hooks::use_navigate();
    let href = browse_source_path(&info.id);
    let target = href.clone();
    let name = info.name.clone();

    view! {
        <SortableItem sortable=sortable id=info.id.clone() class="group/card relative">
            <a
                href=href
                class="group flex items-center gap-3 rounded-lg border border-ink/25 bg-card py-3 pr-3 pl-8 shadow-[2px_2px_0_var(--panel-shadow)] transition-all hover:-translate-x-0.5 hover:-translate-y-0.5 hover:border-ink/50 hover:bg-muted/80 hover:shadow-[4px_4px_0_var(--panel-shadow)]"
                on:click=move |ev: leptos::ev::MouseEvent| {
                    if ev.ctrl_key() || ev.meta_key() {
                        return;
                    }
                    ev.prevent_default();
                    navigate(&target, Default::default());
                }
            >
                <SourceIcon
                    url=info.icon_url.clone()
                    name=info.name.clone()
                    class="size-10 shrink-0"
                />

                <div class="min-w-0 flex-1">
                    <div class="flex items-center gap-1.5">
                        <p class="truncate font-medium">{info.name.clone()}</p>
                        <Show when={
                            let nsfw = info.nsfw;
                            move || nsfw
                        }>
                            <Badge class="shrink-0" variant=BadgeVariant::Destructive>
                                "18+"
                            </Badge>
                        </Show>
                    </div>
                    <p class="font-mono text-[11px] text-muted-foreground">
                        {info.language.clone()}
                    </p>
                </div>

                <PinToggle source_id=info.id.clone() />

                <span class="shrink-0 text-muted-foreground opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100">
                    <Icon icon=CARET_RIGHT size="16px" />
                </span>
            </a>

            <SortableHandle
                sortable=sortable
                id=info.id.clone()
                label=format!("Reorder {name}")
                class="absolute inset-y-0 left-1 flex w-6 cursor-grab touch-none items-center justify-center rounded-sm text-muted-foreground opacity-0 outline-none transition-opacity focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-ring active:cursor-grabbing group-hover/card:opacity-100"
            />
        </SortableItem>
    }
}

#[component]
pub fn PinToggle(source_id: String, #[prop(optional, into)] class: String) -> impl IntoView {
    let class = StoredValue::new(class);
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

    view! {
        <Tooltip>
            <TooltipTrigger>
                <button
                    type="button"
                    aria-label=move || label.get()
                    aria-pressed=move || pinned.get().to_string()
                    class=move || {
                        let state = if pinned.get() {
                            "text-foreground opacity-100"
                        } else {
                            "text-muted-foreground opacity-0 hover:text-foreground group-hover:opacity-100"
                        };
                        let blocked = if disabled.get() { " cursor-not-allowed" } else { "" };
                        format!(
                            "flex size-7 shrink-0 items-center justify-center rounded-md outline-none transition-all hover:bg-background focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-ring {state}{blocked} {}",
                            class.get_value(),
                        )
                    }
                    on:click=move |ev: leptos::ev::MouseEvent| {
                        ev.prevent_default();
                        ev.stop_propagation();
                        store.toggle_pin(&id.get_value());
                    }
                >
                    <Icon
                        icon=PUSH_PIN
                        size="16px"
                        weight=Signal::derive(move || {
                            if pinned.get() { IconWeight::Fill } else { IconWeight::Regular }
                        })
                    />
                </button>
            </TooltipTrigger>
            <TooltipContent>{move || label.get()}</TooltipContent>
        </Tooltip>
    }
}

#[component]
fn AddMoreCard() -> impl IntoView {
    let ui = UISettingsContext::expect();

    view! {
        <button
            type="button"
            class="group flex items-center gap-3 rounded-lg border border-ink/30 border-dashed bg-card/40 p-3 text-left text-muted-foreground transition-colors hover:border-ink/55 hover:bg-muted hover:text-foreground"
            on:click=move |_| ui.open_at(SettingsTabs::Extensions)
        >
            <div class="flex size-10 shrink-0 items-center justify-center rounded bg-muted transition-colors group-hover:bg-background">
                <Icon icon=PLUS size="20px" />
            </div>
            <div class="min-w-0 flex-1">
                <p class="truncate font-medium">"Add more"</p>
                <p class="text-xs">"Install extensions"</p>
            </div>
        </button>
    }
}
