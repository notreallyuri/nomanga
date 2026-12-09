use leptos::prelude::*;
use nomanga_core::extension::config::{Setting, SettingKind};
use std::collections::BTreeMap;

use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::input::Input;
use crate::components::nc::select::*;
use crate::components::nc::skeleton::Skeleton;
use crate::components::nc::switch::Switch;
use crate::services::sources::SourceSettingsState;

/// Multi-value kinds ride in the same `HashMap<String, String>` as everything
/// else, encoded as a JSON array — matching what the React client wrote, so
/// settings saved by either client stay readable by the other.
fn decode_list(raw: &str) -> Vec<String> {
    serde_json::from_str::<Vec<String>>(raw).unwrap_or_default()
}

fn encode_list(values: &[String]) -> String {
    serde_json::to_string(values).unwrap_or_else(|_| "[]".to_owned())
}

fn default_value(kind: &SettingKind) -> String {
    match kind {
        SettingKind::Text { default, .. } => default.clone().unwrap_or_default(),
        SettingKind::Toggle { default } => default.to_string(),
        SettingKind::Select { default, .. } => default.clone().unwrap_or_default(),
        SettingKind::Number { default, .. } => default.map(|n| n.to_string()).unwrap_or_default(),
        SettingKind::MultiSelect { default, .. } => encode_list(default),
        SettingKind::TextList { default, .. } => encode_list(default),
    }
}

fn stacked(kind: &SettingKind) -> bool {
    matches!(
        kind,
        SettingKind::MultiSelect { .. } | SettingKind::TextList { .. }
    )
}

#[component]
pub fn ExtensionSettings(source_id: String) -> impl IntoView {
    let state = SourceSettingsState::new(source_id.clone());
    let source_id = StoredValue::new(source_id);

    let saved = Signal::derive(move || {
        let Some(data) = state.data.get() else {
            return BTreeMap::new();
        };

        data.schema
            .iter()
            .map(|setting| {
                let value = data
                    .values
                    .get(&setting.id)
                    .cloned()
                    .unwrap_or_else(|| default_value(&setting.kind));
                (setting.id.clone(), value)
            })
            .collect()
    });

    let current = Signal::derive(move || state.draft.get().unwrap_or_else(|| saved.get()));
    let dirty = Signal::derive(move || state.draft.get().is_some_and(|draft| draft != saved.get()));

    let set_value = move |id: String, value: String| {
        let mut next = current.get_untracked();
        next.insert(id, value);
        state.draft.set(Some(next));
    };

    view! {
        {move || match (state.data.get(), state.error.get()) {
            (_, Some(err)) => view! { <p class="text-destructive text-sm">{err}</p> }.into_any(),
            (None, _) => view! { <Skeleton class="h-24" /> }.into_any(),
            (Some(data), _) if data.schema.is_empty() => {
                view! {
                    <p class="text-muted-foreground text-sm">
                        "This source has no settings of its own."
                    </p>
                }
                    .into_any()
            }
            (Some(data), _) => {
                view! {
                    <div class="divide-y divide-border">
                        {data
                            .schema
                            .into_iter()
                            .map(|setting| {
                                view! { <SettingField setting=setting current=current set_value=set_value /> }
                            })
                            .collect_view()}
                    </div>

                    <div class="flex justify-end gap-2 pt-4">
                        <Button
                            variant=ButtonVariant::Outline
                            disabled=Signal::derive(move || !dirty.get())
                            on_click=Callback::new(move |_| state.draft.set(None))
                        >
                            "Discard"
                        </Button>
                        <Button
                            disabled=Signal::derive(move || !dirty.get() || state.saving.get())
                            on_click=Callback::new(move |_| {
                                state.save(source_id.get_value())
                            })
                        >
                            {move || if state.saving.get() { "Saving…" } else { "Save" }}
                        </Button>
                    </div>
                }
                    .into_any()
            }
        }}
    }
}

#[component]
fn SettingField(
    setting: Setting,
    current: Signal<BTreeMap<String, String>>,
    set_value: impl Fn(String, String) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let id = setting.id.clone();
    let value = Signal::derive({
        let id = id.clone();
        move || current.get().get(&id).cloned().unwrap_or_default()
    });

    let is_stacked = stacked(&setting.kind);
    let label = setting.label.clone();
    let description = setting.description.clone();

    let control = view! { <Control kind=setting.kind.clone() value=value id=id.clone() set_value=set_value /> };

    view! {
        <div class=if is_stacked {
            "flex flex-col gap-3 py-4"
        } else {
            "flex items-center justify-between gap-6 py-4"
        }>
            <div class="min-w-0">
                <p class="font-medium text-sm">{label}</p>
                {description
                    .map(|d| view! { <p class="mt-0.5 text-muted-foreground text-xs">{d}</p> })}
            </div>
            <div class=if is_stacked { "" } else { "w-64 shrink-0" }>{control}</div>
        </div>
    }
}

#[component]
fn Control(
    kind: SettingKind,
    value: Signal<String>,
    id: String,
    set_value: impl Fn(String, String) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let id = StoredValue::new(id);

    match kind {
        SettingKind::Text {
            secret,
            placeholder,
            ..
        } => {
            let model = RwSignal::new(value.get_untracked());
            Effect::new(move |_| {
                let next = value.get();
                if model.get_untracked() != next {
                    model.set(next);
                }
            });
            Effect::new(move |_| {
                let next = model.get();
                if value.get_untracked() != next {
                    set_value(id.get_value(), next);
                }
            });

            view! {
                <Input
                    model=model
                    input_type=if secret {
                        crate::components::nc::input::InputType::Password
                    } else {
                        crate::components::nc::input::InputType::Text
                    }
                    attr:placeholder=placeholder.unwrap_or_default()
                />
            }
            .into_any()
        }

        SettingKind::Toggle { .. } => {
            let checked = RwSignal::new(value.get_untracked() == "true");
            Effect::new(move |_| {
                let next = value.get() == "true";
                if checked.get_untracked() != next {
                    checked.set(next);
                }
            });
            Effect::new(move |_| {
                let next = checked.get();
                if (value.get_untracked() == "true") != next {
                    set_value(id.get_value(), next.to_string());
                }
            });

            view! {
                <div class="flex justify-end">
                    <Switch checked=checked />
                </div>
            }
            .into_any()
        }

        SettingKind::Number { min, max, .. } => {
            let model = RwSignal::new(value.get_untracked());
            Effect::new(move |_| {
                let next = value.get();
                if model.get_untracked() != next {
                    model.set(next);
                }
            });
            Effect::new(move |_| {
                let next = model.get();
                if value.get_untracked() != next {
                    set_value(id.get_value(), next);
                }
            });

            view! {
                <Input
                    model=model
                    input_type=crate::components::nc::input::InputType::Number
                    attr:min=min.map(|m| m.to_string())
                    attr:max=max.map(|m| m.to_string())
                />
            }
            .into_any()
        }

        SettingKind::Select { options, .. } => {
            let picked = RwSignal::new(Some(value.get_untracked()));
            Effect::new(move |_| {
                let next = value.get();
                if picked.get_untracked().as_deref() != Some(next.as_str()) {
                    picked.set(Some(next));
                }
            });
            Effect::new(move |_| {
                let Some(next) = picked.get() else { return };
                if value.get_untracked() != next {
                    set_value(id.get_value(), next);
                }
            });

            let labels = StoredValue::new(options);

            view! {
                <Select value=picked>
                    <SelectTrigger>
                        <SelectValue placeholder="Select">
                            {move || {
                                let current = picked.get().unwrap_or_default();
                                labels
                                    .with_value(|opts| {
                                        opts.iter()
                                            .find(|o| o.id == current)
                                            .map(|o| o.label.clone())
                                            .unwrap_or(current)
                                    })
                            }}
                        </SelectValue>
                    </SelectTrigger>
                    <SelectPortal>
                        <SelectContent>
                            {move || {
                                labels
                                    .get_value()
                                    .into_iter()
                                    .map(|option| {
                                        view! { <SelectItem value=option.id>{option.label}</SelectItem> }
                                    })
                                    .collect_view()
                            }}
                        </SelectContent>
                    </SelectPortal>
                </Select>
            }
            .into_any()
        }

        SettingKind::MultiSelect { options, .. } => {
            let selected = Signal::derive(move || decode_list(&value.get()));

            view! {
                <div class="flex flex-wrap gap-2">
                    {options
                        .into_iter()
                        .map(|option| {
                            let option_id = option.id.clone();
                            let on = Signal::derive({
                                let option_id = option_id.clone();
                                move || selected.get().contains(&option_id)
                            });
                            view! {
                                <button
                                    type="button"
                                    class=move || {
                                        if on.get() {
                                            "rounded-full border border-primary bg-primary px-3 py-1 text-primary-foreground text-xs"
                                        } else {
                                            "rounded-full border border-border px-3 py-1 text-xs hover:border-foreground/30"
                                        }
                                    }
                                    on:click=move |_| {
                                        let mut next = selected.get_untracked();
                                        if let Some(pos) = next.iter().position(|v| *v == option_id) {
                                            next.remove(pos);
                                        } else {
                                            next.push(option_id.clone());
                                        }
                                        set_value(id.get_value(), encode_list(&next));
                                    }
                                >
                                    {option.label}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
            }
            .into_any()
        }

        SettingKind::TextList { placeholder, .. } => {
            let items = Signal::derive(move || decode_list(&value.get()));
            let entry = RwSignal::new(String::new());

            let add = move || {
                let trimmed = entry.get_untracked().trim().to_owned();
                if trimmed.is_empty() {
                    return;
                }
                let mut next = items.get_untracked();
                if !next.contains(&trimmed) {
                    next.push(trimmed);
                    set_value(id.get_value(), encode_list(&next));
                }
                entry.set(String::new());
            };

            view! {
                <div class="space-y-2">
                    <div class="flex gap-2">
                        <Input
                            model=entry
                            attr:placeholder=placeholder.unwrap_or_default()
                            on:keydown=move |ev| {
                                if ev.key() == "Enter" {
                                    add();
                                }
                            }
                        />
                        <Button size=ButtonSize::Sm on_click=Callback::new(move |_| add())>
                            "Add"
                        </Button>
                    </div>
                    <div class="flex flex-wrap gap-2">
                        {move || {
                            items
                                .get()
                                .into_iter()
                                .map(|item| {
                                    let removed = item.clone();
                                    view! {
                                        <span class="flex items-center gap-1 rounded-full border border-border px-3 py-1 text-xs">
                                            {item}
                                            <button
                                                type="button"
                                                class="text-muted-foreground hover:text-destructive"
                                                on:click=move |_| {
                                                    let next: Vec<String> = items
                                                        .get_untracked()
                                                        .into_iter()
                                                        .filter(|v| *v != removed)
                                                        .collect();
                                                    set_value(id.get_value(), encode_list(&next));
                                                }
                                            >
                                                "×"
                                            </button>
                                        </span>
                                    }
                                })
                                .collect_view()
                        }}
                    </div>
                </div>
            }
            .into_any()
        }
    }
}
