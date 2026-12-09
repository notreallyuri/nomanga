use leptos::prelude::*;
use nomanga_dto::debug::TableCount;

use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::checkbox::Checkbox;
use crate::components::nc::select::*;
use crate::components::nc::skeleton::Skeleton;
use crate::components::settings::components::{SettingAction, SettingGroup};
use crate::components::settings::sections::network_log::NetworkLog;
use crate::services::cache::format_bytes;
use crate::services::debug::{Debug, LibraryLock, TableBrowserState};

#[component]
pub fn DeveloperSection() -> impl IntoView {
    let debug = Debug::expect();
    debug.ensure_loaded();

    view! {
        {move || match (debug.state.get(), debug.error.get()) {
            (_, Some(err)) => view! { <p class="text-destructive text-sm">{err}</p> }.into_any(),
            (None, _) => view! { <Skeleton class="h-64" /> }.into_any(),
            (Some(data), _) => {
                let abi = data.abi_version;
                view! {
                    <SettingGroup title="Build">
                        <Facts rows=vec![
                            ("App version".to_owned(), data.app_version.clone(), None),
                            ("Extension ABI".to_owned(), abi.to_string(), None),
                            ("Device name".to_owned(), data.device_name.clone(), None),
                            (
                                "Cover cache".to_owned(),
                                format!(
                                    "{} files · {}",
                                    data.image_cache.file_count,
                                    format_bytes(data.image_cache.total_bytes),
                                ),
                                None,
                            ),
                        ] />
                    </SettingGroup>

                    <SettingGroup title="Paths">
                        <Facts
                            mono=true
                            rows=data
                                .paths
                                .iter()
                                .map(|p| {
                                    (
                                        p.name.clone(),
                                        if p.path.is_empty() { "—".to_owned() } else { p.path.clone() },
                                        (!p.exists).then(|| "missing".to_owned()),
                                    )
                                })
                                .collect()
                        />
                    </SettingGroup>

                    <SettingGroup title="Extensions">
                        {if data.extensions.is_empty() {
                            view! {
                                <p class="py-3 text-muted-foreground text-sm">
                                    "No extensions installed."
                                </p>
                            }
                                .into_any()
                        } else {
                            view! {
                                <Facts rows=data
                                    .extensions
                                    .iter()
                                    .map(|e| {
                                        (
                                            e.id.clone(),
                                            format!(
                                                "v{} · ABI {} · {} source{}",
                                                e.version,
                                                e.abi_version,
                                                e.sources.len(),
                                                if e.sources.len() == 1 { "" } else { "s" },
                                            ),
                                            (e.abi_version != abi).then(|| "ABI mismatch".to_owned()),
                                        )
                                    })
                                    .collect() />
                            }
                                .into_any()
                        }}
                    </SettingGroup>

                    <SettingGroup title="Network">
                        <NetworkLog />
                    </SettingGroup>

                    <SettingGroup title="Library lock">
                        <ResetLibraryLock />
                    </SettingGroup>

                    <SettingGroup title="Database">
                        <TableBrowser tables=data.tables.clone() />
                    </SettingGroup>
                }
                    .into_any()
            }
        }}
    }
}

#[component]
fn ResetLibraryLock() -> impl IntoView {
    let lock = LibraryLock::expect();
    lock.ensure_loaded();
    let has_password = Signal::derive(move || lock.is_set.get().unwrap_or(false));

    view! {
        <SettingAction
            label="Reset library lock"
            description=move || {
                if has_password.get() {
                    "Clears the library password and unlocks every locked category. No password needed."
                } else {
                    "No library password is set."
                }
            }
            action_label=move || {
                if lock.busy.get() { "Resetting…" } else { "Reset lock" }
            }
            disabled=Signal::derive(move || !has_password.get() || lock.busy.get())
            on_action=Callback::new(move |_| lock.clear())
        />
    }
}

#[component]
fn Facts(
    rows: Vec<(String, String, Option<String>)>,
    #[prop(optional)] mono: bool,
) -> impl IntoView {
    let value_class = if mono {
        "min-w-0 truncate text-muted-foreground text-xs font-mono"
    } else {
        "min-w-0 truncate text-muted-foreground text-xs"
    };

    view! {
        <div class="divide-y divide-border">
            {rows
                .into_iter()
                .map(|(label, value, warning)| {
                    let title = value.clone();
                    view! {
                        <div class="flex items-baseline justify-between gap-6 py-2.5">
                            <span class="shrink-0 font-medium text-sm">{label}</span>
                            <span class=value_class title=title>
                                {value}
                                {warning
                                    .map(|w| {
                                        view! { <span class="ml-2 text-destructive">{format!("({w})")}</span> }
                                    })}
                            </span>
                        </div>
                    }
                })
                .collect_view()}
        </div>
    }
}

#[component]
fn TableBrowser(tables: Vec<TableCount>) -> impl IntoView {
    let first = tables
        .first()
        .map(|t| t.name.clone())
        .unwrap_or_else(|| "manga".to_owned());
    let browser = TableBrowserState::new(first.clone());
    let tables = StoredValue::new(tables);

    let checks = RwSignal::new(Vec::<RwSignal<bool>>::new());
    let picked = RwSignal::new(Some(first));

    Effect::new(move |_| {
        if let Some(name) = picked.get() {
            if browser.name.get_untracked() != name {
                browser.name.set(name);
                browser.page.set(0);
            }
        }
    });

    let rows = Signal::derive(move || browser.data.get().map(|d| d.rows).unwrap_or_default());

    Effect::new(move |_| {
        let count = rows.get().len();
        checks.set((0..count).map(|_| RwSignal::new(false)).collect());
    });

    let selected = Signal::derive(move || {
        checks
            .get()
            .into_iter()
            .enumerate()
            .filter(|(_, check)| check.get())
            .map(|(i, _)| i)
            .collect::<Vec<_>>()
    });
    let columns = Signal::derive(move || browser.data.get().map(|d| d.columns).unwrap_or_default());
    let total = Signal::derive(move || browser.data.get().map(|d| d.total).unwrap_or(0.0));
    let last_page = Signal::derive(move || {
        let size = browser.data.get().map(|d| d.page_size).unwrap_or(50).max(1) as f64;
        ((total.get() / size).ceil() as u32).saturating_sub(1)
    });
    let all_selected = Signal::derive(move || {
        let checks = checks.get();
        !checks.is_empty() && checks.iter().all(|check| check.get())
    });

    let set_all = move |on: bool| {
        for check in checks.get_untracked() {
            check.set(on);
        }
    };

    let go = move |next: u32| browser.page.set(next);

    view! {
        <div class="space-y-3 py-3">
            <div class="flex items-center gap-2">
                <div class="w-64">
                    <Select value=picked>
                        <SelectTrigger>
                            <SelectValue placeholder="Table">
                                {move || picked.get().unwrap_or_default()}
                            </SelectValue>
                        </SelectTrigger>
                        <SelectPortal>
                            <SelectContent>
                                {tables
                                    .get_value()
                                    .into_iter()
                                    .map(|t| {
                                        let label = format!("{} ({})", t.name, t.rows);
                                        view! { <SelectItem value=t.name>{label}</SelectItem> }
                                    })
                                    .collect_view()}
                            </SelectContent>
                        </SelectPortal>
                    </Select>
                </div>

                <span class="text-muted-foreground text-xs tabular-nums">
                    {move || {
                        let total = total.get() as u64;
                        format!("{total} row{}", if total == 1 { "" } else { "s" })
                    }}
                </span>

                <Button
                    size=ButtonSize::Sm
                    variant=ButtonVariant::Outline
                    disabled=Signal::derive(move || {
                        selected.get().is_empty() || browser.exporting.get()
                    })
                    on_click=Callback::new(move |_| {
                        let all = rows.get_untracked();
                        let chosen = selected
                            .get_untracked()
                            .iter()
                            .filter_map(|i| all.get(*i).cloned())
                            .collect();
                        browser.export(columns.get_untracked(), chosen);
                    })
                >
                    {move || {
                        if browser.exporting.get() {
                            "Exporting…".to_owned()
                        } else {
                            match selected.get().len() {
                                0 => "Export".to_owned(),
                                n => format!("Export ({n})"),
                            }
                        }
                    }}
                </Button>

                <div class="ml-auto flex items-center gap-2">
                    <Button
                        size=ButtonSize::Sm
                        variant=ButtonVariant::Outline
                        disabled=Signal::derive(move || browser.page.get() == 0)
                        on_click=Callback::new(move |_| go(browser.page.get_untracked() - 1))
                    >
                        "Prev"
                    </Button>
                    <span class="text-muted-foreground text-xs tabular-nums">
                        {move || format!("{} / {}", browser.page.get() + 1, last_page.get() + 1)}
                    </span>
                    <Button
                        size=ButtonSize::Sm
                        variant=ButtonVariant::Outline
                        disabled=Signal::derive(move || browser.page.get() >= last_page.get())
                        on_click=Callback::new(move |_| go(browser.page.get_untracked() + 1))
                    >
                        "Next"
                    </Button>
                </div>
            </div>

            <Show
                when=move || { !rows.get().is_empty() }
                fallback=move || {
                    view! {
                        <Show
                            when=move || browser.data.get().is_none()
                            fallback=|| {
                                view! {
                                    <p class="py-6 text-center text-muted-foreground text-sm">
                                        "No rows."
                                    </p>
                                }
                            }
                        >
                            <Skeleton class="h-40" />
                        </Show>
                    }
                }
            >
                <div class="overflow-x-auto rounded border border-border">
                    <table class="w-max min-w-full text-xs">
                        <thead class="bg-muted/50">
                            <tr>
                                <th class="w-8 px-2 py-1.5">
                                    <SelectAll all_selected=all_selected set_all=set_all />
                                </th>
                                {move || {
                                    columns
                                        .get()
                                        .into_iter()
                                        .map(|c| {
                                            view! {
                                                <th class="whitespace-nowrap px-2 py-1.5 text-left font-medium">
                                                    {c}
                                                </th>
                                            }
                                        })
                                        .collect_view()
                                }}
                            </tr>
                        </thead>
                        <tbody class="font-mono">
                            {move || {
                                rows
                                    .get()
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, row)| {
                                        view! {
                                            <tr class="border-border border-t">
                                                <td class="px-2 py-1">
                                                    {move || {
                                                        checks
                                                            .get()
                                                            .get(i)
                                                            .map(|check| view! { <Checkbox checked=*check /> })
                                                    }}
                                                </td>
                                                {row
                                                    .into_iter()
                                                    .map(|cell| {
                                                        let title = cell
                                                            .clone()
                                                            .unwrap_or_else(|| "NULL".to_owned());
                                                        view! {
                                                            <td class="max-w-56 truncate px-2 py-1" title=title>
                                                                {match cell {
                                                                    Some(text) => view! { {text} }.into_any(),
                                                                    None => {
                                                                        view! {
                                                                            <span class="text-muted-foreground italic">"NULL"</span>
                                                                        }
                                                                            .into_any()
                                                                    }
                                                                }}
                                                            </td>
                                                        }
                                                    })
                                                    .collect_view()}
                                            </tr>
                                        }
                                    })
                                    .collect_view()
                            }}
                        </tbody>
                    </table>
                </div>
            </Show>
        </div>
    }
}

#[component]
fn SelectAll(
    all_selected: Signal<bool>,
    set_all: impl Fn(bool) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let checked = RwSignal::new(false);

    Effect::new(move |_| {
        let on = all_selected.get();
        if checked.get_untracked() != on {
            checked.set(on);
        }
    });

    Effect::new(move |_| {
        let on = checked.get();
        if all_selected.get_untracked() != on {
            set_all(on);
        }
    });

    view! { <Checkbox checked=checked /> }
}
