use leptos::children::ViewFn;
use leptos::prelude::*;
use nocomponents::cn;
use nomanga_core::extension::common::SelectOption;
use phosphor_leptos::{CARET_UP_DOWN, Icon, IconWeight, MINUS, X};

use crate::components::nc::button::ButtonVariant;
use crate::components::nc::combobox::{
    Align, Combobox, ComboboxContent, ComboboxItem, ComboboxTrigger, ComboboxValue,
};
use crate::components::nc::command::{CommandEmpty, CommandInput, CommandList};

const TRIGGER_CLASS: &str = "w-full justify-between font-normal normal-case tracking-normal";
const PANEL_CLASS: &str = "w-72 gap-0 p-0";

#[derive(Clone, Copy, PartialEq)]
pub enum TriState {
    Neutral,
    Included,
    Excluded,
}

/// The chip shape both multi-select controls draw, so the dense list and the
/// searchable one stay the same object at a glance.
pub fn chip_class(state: TriState) -> &'static str {
    match state {
        TriState::Neutral => {
            "inline-flex items-center gap-1 rounded-full border border-border px-2.5 py-1 text-muted-foreground text-xs transition-colors hover:border-foreground/40"
        }
        TriState::Included => {
            "inline-flex items-center gap-1 rounded-full border border-primary bg-primary px-2.5 py-1 text-primary-foreground text-xs transition-colors"
        }
        TriState::Excluded => {
            "inline-flex items-center gap-1 rounded-full border border-destructive bg-destructive/10 px-2.5 py-1 text-destructive text-xs line-through transition-colors"
        }
    }
}

/// Neutral to included, included to excluded where the source allows it, and
/// back to neutral otherwise.
pub fn cycle(
    included: &[String],
    excluded: &[String],
    id: &str,
    supports_exclusion: bool,
) -> (Vec<String>, Vec<String>) {
    let state = state_of(included, excluded, id);

    let mut next_included: Vec<String> = included.iter().filter(|x| *x != id).cloned().collect();
    let mut next_excluded: Vec<String> = excluded.iter().filter(|x| *x != id).cloned().collect();

    match state {
        TriState::Neutral => next_included.push(id.to_owned()),
        TriState::Included if supports_exclusion => next_excluded.push(id.to_owned()),
        _ => {}
    }

    (next_included, next_excluded)
}

pub fn state_of(included: &[String], excluded: &[String], id: &str) -> TriState {
    if included.iter().any(|x| x == id) {
        TriState::Included
    } else if excluded.iter().any(|x| x == id) {
        TriState::Excluded
    } else {
        TriState::Neutral
    }
}

#[component]
pub fn SearchableSelect(
    options: Vec<SelectOption>,
    #[prop(into)] value: Signal<Option<String>>,
    #[prop(default = "Any")] placeholder: &'static str,
    on_change: Callback<Option<String>>,
) -> impl IntoView {
    let options = StoredValue::new(options);
    let label_for = move |id: &str| {
        options.with_value(|options| {
            options
                .iter()
                .find(|option| option.id == id)
                .map(|option| option.label.clone())
        })
    };

    let selected_value = RwSignal::new(value.get_untracked());
    let display_value = RwSignal::new(value.get_untracked().as_deref().and_then(label_for));

    Effect::new(move |_| {
        let next = value.get();
        if selected_value.get_untracked() != next {
            selected_value.set(next.clone());
        }
        let next_display = next.as_deref().and_then(label_for);
        if display_value.get_untracked() != next_display {
            display_value.set(next_display);
        }
    });

    view! {
        <Combobox
            value=selected_value
            display_value=display_value
            on_value_change=Callback::new(move |next: Option<String>| {
                if next != value.get_untracked() {
                    on_change.run(next);
                }
            })
            class="block w-full"
        >
            <ComboboxTrigger
                variant=ButtonVariant::Outline
                class=TRIGGER_CLASS
                icon=ViewFn::from(|| view! { <Icon icon=CARET_UP_DOWN attr:class="opacity-50" /> })
            >
                <ComboboxValue placeholder=placeholder />
            </ComboboxTrigger>

            <ComboboxContent align=Align::Start class=PANEL_CLASS>
                <CommandInput placeholder="Search\u{2026}" />
                <CommandList>
                    <CommandEmpty>"No results."</CommandEmpty>
                    {options
                        .get_value()
                        .into_iter()
                        .map(|option| {
                            let label = option.label.clone();
                            view! {
                                <ComboboxItem value=option.id label=label.clone() keywords=label.clone()>
                                    {label.clone()}
                                </ComboboxItem>
                            }
                        })
                        .collect_view()}
                </CommandList>
            </ComboboxContent>
        </Combobox>
    }
}

#[component]
pub fn SearchableMultiSelect(
    options: Vec<SelectOption>,
    #[prop(into)] included: Signal<Vec<String>>,
    #[prop(into)] excluded: Signal<Vec<String>>,
    supports_exclusion: bool,
    on_change: Callback<(Vec<String>, Vec<String>)>,
) -> impl IntoView {
    let options = StoredValue::new(options);

    let label_for = move |id: &str| {
        options.with_value(|options| {
            options
                .iter()
                .find(|option| option.id == id)
                .map(|option| option.label.clone())
                .unwrap_or_else(|| id.to_owned())
        })
    };

    let chips = Signal::derive(move || {
        included
            .get()
            .into_iter()
            .map(|id| (id, TriState::Included))
            .chain(
                excluded
                    .get()
                    .into_iter()
                    .map(|id| (id, TriState::Excluded)),
            )
            .collect::<Vec<_>>()
    });

    let drop = move |id: String| {
        let next_included = included
            .get_untracked()
            .into_iter()
            .filter(|x| *x != id)
            .collect();
        let next_excluded = excluded
            .get_untracked()
            .into_iter()
            .filter(|x| *x != id)
            .collect();

        on_change.run((next_included, next_excluded));
    };

    view! {
        <div class="space-y-1.5">
            <Show when=move || !chips.get().is_empty()>
                <div class="flex flex-wrap gap-1.5">
                    {move || {
                        chips
                            .get()
                            .into_iter()
                            .map(|(id, state)| {
                                let label = label_for(&id);
                                view! {
                                    <button
                                        type="button"
                                        class=chip_class(state)
                                        on:click=move |_| drop(id.clone())
                                    >
                                        <Show when=move || state == TriState::Excluded>
                                            <Icon icon=MINUS size="10px" weight=IconWeight::Bold />
                                        </Show>
                                        {label.clone()}
                                        <Icon icon=X size="10px" weight=IconWeight::Bold />
                                    </button>
                                }
                            })
                            .collect_view()
                    }}
                </div>
            </Show>

            <Combobox multiple=true close_on_select=false class="block w-full">
                <ComboboxTrigger
                    variant=ButtonVariant::Outline
                    class=TRIGGER_CLASS
                    icon=ViewFn::from(|| {
                        view! { <Icon icon=CARET_UP_DOWN attr:class="opacity-50" /> }
                    })
                >
                    <span class=move || {
                        cn!(
                            "truncate",
                            if chips.with(Vec::is_empty) {
                                "text-muted-foreground"
                            } else {
                                ""
                            },
                        )
                    }>
                        {move || {
                            let count = chips.get().len();
                            if count > 0 {
                                format!("{count} selected")
                            } else {
                                "Select\u{2026}".to_owned()
                            }
                        }}
                    </span>
                </ComboboxTrigger>

                <ComboboxContent align=Align::Start class=PANEL_CLASS>
                    <CommandInput placeholder="Search\u{2026}" />
                    <CommandList>
                        <CommandEmpty>"No results."</CommandEmpty>
                        {options
                            .get_value()
                            .into_iter()
                            .map(|option| {
                                let id_for_select = option.id.clone();
                                let id_for_state = option.id.clone();
                                let is_included = Signal::derive({
                                    let id = id_for_state.clone();
                                    move || {
                                        state_of(&included.get(), &excluded.get(), &id)
                                            == TriState::Included
                                    }
                                });
                                let is_excluded = Signal::derive({
                                    let id = id_for_state.clone();
                                    move || {
                                        state_of(&included.get(), &excluded.get(), &id)
                                            == TriState::Excluded
                                    }
                                });
                                let label = option.label.clone();

                                view! {
                                    <ComboboxItem
                                        value=option.id
                                        label=label.clone()
                                        keywords=label.clone()
                                        close_on_select=false
                                        selected=is_included
                                        indeterminate=is_excluded
                                        indeterminate_icon=ViewFn::from(|| {
                                            view! {
                                                <Icon
                                                    icon=MINUS
                                                    size="12px"
                                                    weight=IconWeight::Bold
                                                    attr:class="text-destructive"
                                                />
                                            }
                                        })
                                        on_select=Callback::new(move |_| {
                                            let next = cycle(
                                                &included.get_untracked(),
                                                &excluded.get_untracked(),
                                                &id_for_select,
                                                supports_exclusion,
                                            );
                                            on_change.run(next);
                                        })
                                    >
                                        {label.clone()}
                                    </ComboboxItem>
                                }
                            })
                            .collect_view()}
                    </CommandList>
                </ComboboxContent>
            </Combobox>
        </div>
    }
}
