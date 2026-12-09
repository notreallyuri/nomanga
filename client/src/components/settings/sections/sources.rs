use leptos::prelude::*;
use nomanga_core::extension::source::SourceInfo;
use phosphor_leptos::{ARROW_LEFT, CARET_RIGHT, Icon, MAGNIFYING_GLASS, SHIELD_CHECK};

use crate::components::challenge_dialog::ChallengeDialog;
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::collapsible::*;
use crate::components::nc::input::Input;
use crate::components::nc::select::*;
use crate::components::nc::skeleton::Skeleton;
use crate::components::nc::switch::Switch;
use crate::components::settings::components::{SettingAction, SettingGroup, SettingRow};
use crate::components::settings::SettingsTabs;
use crate::components::settings::context::UISettingsContext;
use crate::components::settings::sections::source_settings_form::ExtensionSettings;
use crate::components::source_icon::SourceIcon;
use crate::services::settings::SettingsStore;
use crate::services::sources::Sources;

const LIBRARY_DEFAULT: &str = "library-default";

/// Which screen the section shows. Coarse on purpose: the rows change with
/// every toggle, and anything that rebuilt the tree on them would remount the
/// search box and the open detail page under the viewer's cursor.
#[derive(Clone, PartialEq, Eq)]
enum ViewMode {
    Error(String),
    Loading,
    Detail(String),
    Empty,
    List,
}

/// A group as the list draws it. Equal while its title and its sources are,
/// whatever their preferences say, so flipping a switch does not rebuild the
/// group -- and with it the collapsible's open state.
#[derive(Clone)]
struct GroupSummary {
    title: String,
    infos: Vec<SourceInfo>,
}

impl PartialEq for GroupSummary {
    fn eq(&self, other: &Self) -> bool {
        self.title == other.title
            && self.infos.len() == other.infos.len()
            && self
                .infos
                .iter()
                .zip(&other.infos)
                .all(|(a, b)| a.id == b.id && a.name == b.name)
    }
}

impl GroupSummary {
    fn key(&self) -> (String, Vec<String>) {
        (
            self.title.clone(),
            self.infos.iter().map(|info| info.id.clone()).collect(),
        )
    }
}

#[component]
pub fn SourceSection() -> impl IntoView {
    let sources = Sources::expect();
    sources.ensure_loaded();
    let ui = UISettingsContext::expect();
    let query = RwSignal::new(String::new());

    let mode = Memo::new(move |_| {
        if let Some(err) = sources.error.get() {
            return ViewMode::Error(err);
        }

        if sources.rows.with(Option::is_none) || sources.extensions.with(Option::is_none) {
            return ViewMode::Loading;
        }

        if let Some(target) = ui.source_target.get()
            && sources.rows.with(|rows| {
                rows.as_ref()
                    .is_some_and(|rows| rows.iter().any(|row| row.info.id == target))
            })
        {
            return ViewMode::Detail(target);
        }

        if sources
            .rows
            .with(|rows| rows.as_ref().is_some_and(Vec::is_empty))
        {
            return ViewMode::Empty;
        }

        ViewMode::List
    });

    let groups = Memo::new(move |_| {
        let needle = query.get().trim().to_lowercase();

        sources.rows.with(|rows| {
            sources.extensions.with(|extensions| {
                let rows = rows.as_deref().unwrap_or_default();
                let extensions = extensions.as_deref().unwrap_or_default();

                let matches: Vec<&SourceInfo> = rows
                    .iter()
                    .map(|row| &row.info)
                    .filter(|info| {
                        needle.is_empty()
                            || info.name.to_lowercase().contains(&needle)
                            || info.language.to_lowercase().contains(&needle)
                    })
                    .collect();

                let mut groups: Vec<GroupSummary> = extensions
                    .iter()
                    .map(|extension| GroupSummary {
                        title: extension.info.name.clone(),
                        infos: extension
                            .sources
                            .iter()
                            .filter_map(|source| {
                                matches
                                    .iter()
                                    .find(|info| info.id == source.id)
                                    .map(|info| (*info).clone())
                            })
                            .collect(),
                    })
                    .filter(|group| !group.infos.is_empty())
                    .collect();

                groups.sort_by(|a, b| a.title.cmp(&b.title));

                let orphans: Vec<SourceInfo> = matches
                    .into_iter()
                    .filter(|info| {
                        !extensions
                            .iter()
                            .any(|e| e.sources.iter().any(|s| s.id == info.id))
                    })
                    .cloned()
                    .collect();

                if !orphans.is_empty() {
                    groups.push(GroupSummary {
                        title: "Other sources".to_owned(),
                        infos: orphans,
                    });
                }

                groups
            })
        })
    });

    let force_open = Signal::derive(move || !query.with(|q| q.trim().is_empty()));

    view! {
        {move || match mode.get() {
            ViewMode::Error(err) => {
                view! { <p class="text-destructive text-sm">{err}</p> }.into_any()
            }
            ViewMode::Loading => {
                view! {
                    <div class="space-y-3">
                        <Skeleton class="h-16" />
                        <Skeleton class="h-16" />
                    </div>
                }
                    .into_any()
            }
            ViewMode::Detail(id) => {
                sources
                    .rows
                    .with_untracked(|rows| {
                        rows.as_ref()?.iter().find(|row| row.info.id == id).map(|row| row.info.clone())
                    })
                    .map(|info| view! { <SourceDetail info=info sources=sources /> })
                    .into_any()
            }
            ViewMode::Empty => {
                view! {
                    <p class="py-10 text-center text-muted-foreground text-sm">
                        "No sources available. Install an extension first."
                    </p>
                }
                    .into_any()
            }
            ViewMode::List => {
                view! {
                    <div class="relative mb-4">
                        <span class="absolute top-1/2 left-3 -translate-y-1/2 text-muted-foreground">
                            <Icon icon=MAGNIFYING_GLASS size="16px" />
                        </span>
                        <Input model=query class="pl-9" attr:placeholder="Search sources…" />
                    </div>

                    <Show
                        when=move || groups.with(|groups| !groups.is_empty())
                        fallback=move || {
                            view! {
                                <p class="py-10 text-center text-muted-foreground text-sm">
                                    {move || format!("No source matches “{}”.", query.get().trim())}
                                </p>
                            }
                        }
                    >
                        <For
                            each=move || groups.get()
                            key=GroupSummary::key
                            children=move |group| {
                                view! {
                                    <ExtensionGroup
                                        title=group.title
                                        infos=group.infos
                                        force_open=force_open
                                        sources=sources
                                    />
                                }
                            }
                        />
                    </Show>
                }
                    .into_any()
            }
        }}
    }
}

#[component]
fn ExtensionGroup(
    title: String,
    infos: Vec<SourceInfo>,
    force_open: Signal<bool>,
    sources: Sources,
) -> impl IntoView {
    let open = RwSignal::new(true);
    let shown = Signal::derive(move || force_open.get() || open.get());

    let animated = RwSignal::new(false);
    Effect::new(move |previous: Option<bool>| {
        let now = open.get();
        if previous.is_some() {
            animated.set(true);
        }
        now
    });

    let total = infos.len();
    let ids = StoredValue::new(infos.iter().map(|info| info.id.clone()).collect::<Vec<_>>());

    // Counted off the live rows rather than the snapshot the group was built
    // from, which deliberately does not change when a switch does.
    let enabled = Memo::new(move |_| {
        sources.rows.with(|rows| {
            rows.as_deref().map_or(0, |rows| {
                ids.with_value(|ids| {
                    rows.iter()
                        .filter(|row| row.preference.enabled && ids.contains(&row.info.id))
                        .count()
                })
            })
        })
    });

    let infos = StoredValue::new(infos);

    view! {
        <Collapsible open=open class="mb-8">
            <CollapsibleTrigger
                class="mb-1 flex w-full items-center gap-2 rounded-sm text-left outline-none focus-visible:ring-2 focus-visible:ring-ring"
                disabled=force_open
            >
                <span class=move || {
                    if shown.get() {
                        "shrink-0 text-muted-foreground transition-transform rotate-90"
                    } else {
                        "shrink-0 text-muted-foreground transition-transform"
                    }
                }>
                    <Icon icon=CARET_RIGHT size="14px" />
                </span>
                <h2 class="font-heading font-semibold text-muted-foreground text-sm uppercase tracking-wide">
                    {title}
                </h2>
                <span class="text-muted-foreground text-xs normal-case">
                    {move || format!("{} of {total} on", enabled.get())}
                </span>
            </CollapsibleTrigger>

            <CollapsibleContent class=move || {
                if animated.get() { "" } else { "animate-none!" }
            }>
                <div class="divide-y divide-border">
                    {infos
                        .get_value()
                        .into_iter()
                        .map(|info| view! { <SourceListRow info=info sources=sources /> })
                        .collect_view()}
                </div>
            </CollapsibleContent>
        </Collapsible>
    }
}

#[component]
fn SourceListRow(info: SourceInfo, sources: Sources) -> impl IntoView {
    let ui = UISettingsContext::expect();
    let id = info.id.clone();
    let toggle_id = info.id.clone();

    let enabled = RwSignal::new(
        sources
            .preference_untracked(&toggle_id)
            .map(|p| p.enabled)
            .unwrap_or(false),
    );
    Effect::new(move |_| {
        let on = sources
            .preference(&toggle_id)
            .map(|p| p.enabled)
            .unwrap_or(false);
        if enabled.get_untracked() != on {
            enabled.set(on);
        }
    });

    // Untracked: tracking the rows here would re-run on every other row's
    // write, racing the sync effect above.
    let switch_id = info.id.clone();
    Effect::new(move |_| {
        let next = enabled.get();
        if let Some(mut preference) = sources.preference_untracked(&switch_id) {
            if preference.enabled != next {
                preference.enabled = next;
                sources.set_preference(preference);
            }
        }
    });

    view! {
        <div class="flex items-center gap-3 py-3">
            <button
                type="button"
                class="flex min-w-0 flex-1 items-center gap-3 text-left"
                on:click=move |_| ui.source_target.set(Some(id.clone()))
            >
                <SourceIcon url=info.icon_url.clone() name=info.name.clone() class="size-8" icon_size=16 />

                <div class="min-w-0">
                    <SourceName name=info.name.clone() nsfw=info.nsfw />
                    <p class="text-muted-foreground text-xs uppercase">{info.language.clone()}</p>
                </div>

                <span class="shrink-0 text-muted-foreground">
                    <Icon icon=CARET_RIGHT size="14px" />
                </span>
            </button>

            <Switch checked=enabled />
        </div>
    }
}

#[component]
fn SourceDetail(info: SourceInfo, sources: Sources) -> impl IntoView {
    let ui = UISettingsContext::expect();
    let id = StoredValue::new(info.id.clone());

    let toggle = move |patch: fn(&mut nomanga_dto::source::SourcePreference, bool), value: bool| {
        if let Some(mut preference) = sources.preference_untracked(&id.get_value()) {
            patch(&mut preference, value);
            sources.set_preference(preference);
        }
    };

    let flag = move |read: fn(&nomanga_dto::source::SourcePreference) -> bool,
                     write: fn(&mut nomanga_dto::source::SourcePreference, bool)| {
        let signal = RwSignal::new(
            sources
                .preference_untracked(&id.get_value())
                .map(|p| read(&p))
                .unwrap_or(false),
        );
        Effect::new(move |_| {
            let on = sources
                .preference(&id.get_value())
                .map(|p| read(&p))
                .unwrap_or(false);
            if signal.get_untracked() != on {
                signal.set(on);
            }
        });
        Effect::new(move |_| {
            let next = signal.get();
            if sources
                .preference_untracked(&id.get_value())
                .is_some_and(|p| read(&p) != next)
            {
                toggle(write, next);
            }
        });
        signal
    };

    let enabled = flag(|p| p.enabled, |p, v| p.enabled = v);
    let private = flag(|p| p.private, |p, v| p.private = v);
    let blur = flag(|p| p.blur_covers, |p, v| p.blur_covers = v);
    let skip = flag(|p| p.skip_updates, |p, v| p.skip_updates = v);
    let hide = flag(|p| p.hide_from_search, |p, v| p.hide_from_search = v);

    let has_challenge = info.challenge.is_some();
    let bypass_enabled = Signal::derive(move || {
        SettingsStore::expect()
            .system()
            .with(|s| s.experimental_cloudflare_bypass)
    });
    let solving = RwSignal::new(false);
    let challenge_source = StoredValue::new(info.clone());

    view! {
        <div>
            <div class="mb-6 flex items-center gap-3">
                <Button
                    size=ButtonSize::Icon
                    variant=ButtonVariant::Ghost
                    on_click=Callback::new(move |_| ui.source_target.set(None))
                >
                    <Icon icon=ARROW_LEFT />
                </Button>
                <SourceIcon url=info.icon_url.clone() name=info.name.clone() class="size-8" icon_size=16 />
                <div class="min-w-0 flex-1">
                    <SourceName name=info.name.clone() nsfw=info.nsfw />
                    <p class="text-muted-foreground text-xs uppercase">{info.language.clone()}</p>
                </div>
            </div>

            <SettingGroup title="Behaviour">
                <SettingRow label="Enabled" description="Show this source and its titles in Browse">
                    <Switch checked=enabled />
                </SettingRow>
                <SettingRow
                    label="Private"
                    description="Keep reading progress, but hide this source from history"
                >
                    <Switch checked=private />
                </SettingRow>
                <SettingRow label="Blur covers" description="Blur cover art until hovered">
                    <Switch checked=blur />
                </SettingRow>
                <SettingRow
                    label="Skip updates"
                    description="Exclude this source from library update runs"
                >
                    <Switch checked=skip />
                </SettingRow>
                <SettingRow
                    label="Hide from search"
                    description="Leave this source out of the search-all-sources results on Browse"
                >
                    <Switch checked=hide />
                </SettingRow>
                <DefaultCategoryRow sources=sources source_id=id.get_value() />
            </SettingGroup>

            <Show when=move || has_challenge>
                <SettingGroup title="Access">
                    <Show
                        when=move || bypass_enabled.get()
                        fallback=move || {
                            view! {
                                <SettingRow
                                    label="Browser check"
                                    description="This source sits behind a Cloudflare browser check. The experimental bypass is off; turn it on in System settings to try it."
                                >
                                    <Button
                                        size=ButtonSize::Sm
                                        variant=ButtonVariant::Outline
                                        on_click=Callback::new(move |_| {
                                            ui.set_active(SettingsTabs::System)
                                        })
                                    >
                                        "Open System settings"
                                    </Button>
                                </SettingRow>
                            }
                        }
                    >
                        <SettingRow
                            label="Browser check (experimental)"
                            description="Clear this source's browser check. Unstable: the clearance lasts until the app is closed."
                        >
                            <Button
                                size=ButtonSize::Sm
                                variant=ButtonVariant::Outline
                                on_click=Callback::new(move |_| solving.set(true))
                            >
                                <Icon icon=SHIELD_CHECK />
                                "Verify"
                            </Button>
                        </SettingRow>
                        <ChallengeDialog
                            source=Signal::derive(move || Some(challenge_source.get_value()))
                            open=solving
                        />
                    </Show>
                </SettingGroup>
            </Show>

            <SettingGroup title="Source settings">
                <SettingAction
                    label="Filters"
                    description="Ask the source for its filter options again. They are cached for a day, so this is only needed when the source changes them sooner."
                    action_label=move || {
                        if sources.refreshing_filters.get() { "Refreshing…" } else { "Refresh" }
                    }
                    disabled=Signal::derive(move || sources.refreshing_filters.get())
                    on_action=Callback::new(move |_| sources.refresh_filters(id.get_value()))
                />

                <div class="pt-2">
                    <p class="mb-4 text-muted-foreground text-xs">
                        "Options provided by the extension itself — API keys, tag filters, language."
                    </p>
                    <ExtensionSettings source_id=id.get_value() />
                </div>
            </SettingGroup>
        </div>
    }
}

#[component]
fn DefaultCategoryRow(sources: Sources, source_id: String) -> impl IntoView {
    let id = StoredValue::new(source_id);

    let picked = RwSignal::new(Some(
        sources
            .preference_untracked(&id.get_value())
            .and_then(|p| p.default_category_id)
            .unwrap_or_else(|| LIBRARY_DEFAULT.to_owned()),
    ));
    Effect::new(move |_| {
        let current = sources
            .preference(&id.get_value())
            .and_then(|p| p.default_category_id)
            .unwrap_or_else(|| LIBRARY_DEFAULT.to_owned());
        if picked.get_untracked().as_deref() != Some(current.as_str()) {
            picked.set(Some(current));
        }
    });
    Effect::new(move |_| {
        let Some(next) = picked.get() else { return };
        let next = (next != LIBRARY_DEFAULT).then_some(next);
        if let Some(mut preference) = sources.preference_untracked(&id.get_value()) {
            if preference.default_category_id != next {
                preference.default_category_id = next;
                sources.set_preference(preference);
            }
        }
    });

    let categories = Signal::derive(move || sources.categories.get().unwrap_or_default());

    view! {
        <SettingRow
            label="Default category"
            description="Where titles added from this source are filed"
        >
            <div class="w-56">
                <Select value=picked>
                    <SelectTrigger>
                        <SelectValue placeholder="Library default">
                            {move || {
                                let current = picked.get().unwrap_or_default();
                                if current == LIBRARY_DEFAULT {
                                    return "Library default".to_owned();
                                }
                                categories
                                    .get()
                                    .into_iter()
                                    .find(|c| c.id == current)
                                    .map(|c| c.name)
                                    .unwrap_or(current)
                            }}
                        </SelectValue>
                    </SelectTrigger>
                    <SelectPortal>
                        <SelectContent>
                            <SelectItem value=LIBRARY_DEFAULT>"Library default"</SelectItem>
                            {move || {
                                categories
                                    .get()
                                    .into_iter()
                                    .map(|category| {
                                        view! {
                                            <SelectItem value=category.id>{category.name}</SelectItem>
                                        }
                                    })
                                    .collect_view()
                            }}
                        </SelectContent>
                    </SelectPortal>
                </Select>
            </div>
        </SettingRow>
    }
}

#[component]
fn SourceName(name: String, nsfw: bool) -> impl IntoView {
    view! {
        <p class="truncate font-medium text-sm">
            {name}
            <Show when=move || nsfw>
                <span class="ml-2 rounded bg-destructive/10 px-1.5 py-0.5 text-destructive text-xs">
                    "18+"
                </span>
            </Show>
        </p>
    }
}
