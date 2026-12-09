use leptos::prelude::*;
use nomanga_core::extension::common::SelectOption;
use nomanga_core::extension::filter::{Filter, FilterValue};
use phosphor_leptos::{ARROW_DOWN, ARROW_UP, Icon, IconWeight, MINUS};

use crate::components::browse::searchable_select::{
    SearchableMultiSelect, SearchableSelect, TriState, chip_class, cycle, state_of,
};
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::input::Input;
use crate::components::nc::label::Label;
use crate::components::nc::select::*;
use crate::components::nc::switch::Switch;

/// Past this many options the flat list stops being readable and the control
/// grows a search box instead.
const SEARCH_THRESHOLD: usize = 12;

fn filter_id(filter: &Filter) -> String {
    match filter {
        Filter::Text { id, .. }
        | Filter::Toggle { id, .. }
        | Filter::Select { id, .. }
        | Filter::MultiSelect { id, .. }
        | Filter::Sort { id, .. } => id.clone(),
    }
}

fn option_count(filter: &Filter) -> Option<usize> {
    match filter {
        Filter::Select { options, .. }
        | Filter::MultiSelect { options, .. }
        | Filter::Sort { options, .. } => Some(options.len()),
        _ => None,
    }
}

#[component]
pub fn FilterPanel(filters: Vec<Filter>, values: RwSignal<Vec<FilterValue>>) -> impl IntoView {
    view! {
        <div class="space-y-5">
            {filters
                .into_iter()
                .map(|filter| view! { <FilterControl filter=filter values=values /> })
                .collect_view()}
            <Show when=move || !values.get().is_empty()>
                <Button
                    size=ButtonSize::Sm
                    variant=ButtonVariant::Ghost
                    on_click=Callback::new(move |_| values.set(Vec::new()))
                >
                    "Clear all filters"
                </Button>
            </Show>
        </div>
    }
}

/// Replaces in place rather than moving the value to the end, so the panel does
/// not reorder itself as it is filled in.
fn set_value(values: RwSignal<Vec<FilterValue>>, next: FilterValue) {
    values.update(
        |values| match values.iter_mut().find(|v| v.id() == next.id()) {
            Some(slot) => *slot = next,
            None => values.push(next),
        },
    );
}

fn clear_value(values: RwSignal<Vec<FilterValue>>, id: &str) {
    let id = id.to_owned();
    values.update(|values| values.retain(|value| value.id() != id));
}

fn value_of(values: RwSignal<Vec<FilterValue>>, id: &str) -> Signal<Option<FilterValue>> {
    let id = id.to_owned();

    Signal::derive(move || {
        values.with(|values| values.iter().find(|value| value.id() == id).cloned())
    })
}

#[component]
fn FilterControl(filter: Filter, values: RwSignal<Vec<FilterValue>>) -> impl IntoView {
    // A source may build its options from the network, and a failed fetch
    // reaches us as an option-less filter. Rendering one leaves a label with
    // nothing under it, which reads as a broken layout rather than an
    // unavailable filter.
    if option_count(&filter) == Some(0) {
        return ().into_any();
    }

    let current = value_of(values, &filter_id(&filter));

    match filter {
        Filter::Sort {
            id,
            label,
            options,
            default,
            can_reverse,
        } => view! {
            <SortControl
                id=id
                label=label
                options=options
                default=default
                can_reverse=can_reverse
                current=current
                values=values
            />
        }
        .into_any(),

        Filter::Select {
            id,
            label,
            options,
            default,
        } => view! {
            <SelectControl
                id=id
                label=label
                options=options
                default=default
                current=current
                values=values
            />
        }
        .into_any(),

        Filter::Toggle { id, label, default } => view! { <ToggleControl id=id label=label default=default current=current values=values /> }
        .into_any(),

        Filter::Text {
            id,
            label,
            placeholder,
        } => view! {
            <TextControl
                id=id
                label=label
                placeholder=placeholder.unwrap_or_default()
                current=current
                values=values
            />
        }
        .into_any(),

        Filter::MultiSelect {
            id,
            label,
            options,
            supports_exclusion,
        } => view! {
            <MultiSelectControl
                id=id
                label=label
                options=options
                supports_exclusion=supports_exclusion
                current=current
                values=values
            />
        }
        .into_any(),
    }
}

#[component]
fn SortControl(
    id: String,
    label: String,
    options: Vec<SelectOption>,
    default: Option<String>,
    can_reverse: bool,
    #[prop(into)] current: Signal<Option<FilterValue>>,
    values: RwSignal<Vec<FilterValue>>,
) -> impl IntoView {
    let id = StoredValue::new(id);
    let fallback = StoredValue::new(default);
    let options = StoredValue::new(options);

    let picked = Signal::derive(move || match current.get() {
        Some(FilterValue::Sort { value, .. }) => Some(value),
        _ => fallback.get_value(),
    });
    let reversed = Signal::derive(move || {
        matches!(
            current.get(),
            Some(FilterValue::Sort { reversed: true, .. })
        )
    });

    let choice = RwSignal::new(picked.get_untracked());

    // Follows the value back from outside -- "Clear all filters" empties the
    // list under the control. The write-back below compares against `picked`,
    // so the echo of this write is a no-op rather than a loop.
    Effect::new(move |_| {
        let next = picked.get();
        if choice.get_untracked() != next {
            choice.set(next);
        }
    });

    Effect::new(move |_| {
        let Some(value) = choice.get() else { return };

        if picked.get_untracked().as_deref() != Some(value.as_str()) {
            set_value(
                values,
                FilterValue::Sort {
                    id: id.get_value(),
                    value,
                    reversed: reversed.get_untracked(),
                },
            );
        }
    });

    let flip = move |_| {
        set_value(
            values,
            FilterValue::Sort {
                id: id.get_value(),
                value: picked.get_untracked().unwrap_or_default(),
                reversed: !reversed.get_untracked(),
            },
        );
    };

    view! {
        <div>
            <Label class="mb-1.5 block text-sm">{label}</Label>
            <div class="flex gap-2">
                <Select value=choice class="flex-1">
                    <SelectTrigger>
                        <SelectValue placeholder="Default" />
                    </SelectTrigger>
                    <SelectPortal>
                        <SelectContent>
                            {options
                                .get_value()
                                .into_iter()
                                .map(|option| {
                                    view! {
                                        <SelectItem value=option.id>{option.label}</SelectItem>
                                    }
                                })
                                .collect_view()}
                        </SelectContent>
                    </SelectPortal>
                </Select>

                <Show when=move || can_reverse>
                    <Button
                        size=ButtonSize::Icon
                        variant=ButtonVariant::Outline
                        attr:aria-label="Reverse sort"
                        on_click=Callback::new(flip)
                    >
                        <Show
                            when=move || reversed.get()
                            fallback=|| view! { <Icon icon=ARROW_DOWN /> }
                        >
                            <Icon icon=ARROW_UP />
                        </Show>
                    </Button>
                </Show>
            </div>
        </div>
    }
}

#[component]
fn SelectControl(
    id: String,
    label: String,
    options: Vec<SelectOption>,
    default: Option<String>,
    #[prop(into)] current: Signal<Option<FilterValue>>,
    values: RwSignal<Vec<FilterValue>>,
) -> impl IntoView {
    let id = StoredValue::new(id);
    let fallback = StoredValue::new(default);
    let searchable = options.len() > SEARCH_THRESHOLD;
    let options = StoredValue::new(options);

    let picked = Signal::derive(move || match current.get() {
        Some(FilterValue::Select { value, .. }) => Some(value),
        _ => fallback.get_value(),
    });

    let choice = RwSignal::new(picked.get_untracked());

    // Follows the value back from outside -- "Clear all filters" empties the
    // list under the control. The write-back below compares against `picked`,
    // so the echo of this write is a no-op rather than a loop.
    Effect::new(move |_| {
        let next = picked.get();
        if choice.get_untracked() != next {
            choice.set(next);
        }
    });

    Effect::new(move |_| {
        let Some(value) = choice.get() else { return };

        if picked.get_untracked().as_deref() != Some(value.as_str()) {
            set_value(
                values,
                FilterValue::Select {
                    id: id.get_value(),
                    value,
                },
            );
        }
    });

    view! {
        <div>
            <Label class="mb-1.5 block text-sm">{label}</Label>

            {if searchable {
                view! {
                    <SearchableSelect
                        options=options.get_value()
                        value=picked
                        on_change=Callback::new(move |next: Option<String>| {
                            match next {
                                Some(value) => {
                                    set_value(
                                        values,
                                        FilterValue::Select {
                                            id: id.get_value(),
                                            value,
                                        },
                                    )
                                }
                                None => clear_value(values, &id.get_value()),
                            }
                        })
                    />
                }
                    .into_any()
            } else {
                view! {
                    <Select value=choice>
                        <SelectTrigger>
                            <SelectValue placeholder="Any" />
                        </SelectTrigger>
                        <SelectPortal>
                            <SelectContent>
                                {options
                                    .get_value()
                                    .into_iter()
                                    .map(|option| {
                                        view! {
                                            <SelectItem value=option.id>{option.label}</SelectItem>
                                        }
                                    })
                                    .collect_view()}
                            </SelectContent>
                        </SelectPortal>
                    </Select>
                }
                    .into_any()
            }}
        </div>
    }
}

#[component]
fn ToggleControl(
    id: String,
    label: String,
    default: bool,
    #[prop(into)] current: Signal<Option<FilterValue>>,
    values: RwSignal<Vec<FilterValue>>,
) -> impl IntoView {
    let id = StoredValue::new(id);

    let picked = Signal::derive(move || match current.get() {
        Some(FilterValue::Toggle { value, .. }) => value,
        _ => default,
    });
    let checked = RwSignal::new(picked.get_untracked());

    // Same pairing as the selects: follow the value in, and only write out
    // what differs from it, so a reset does not write the default back.
    Effect::new(move |_| {
        let next = picked.get();
        if checked.get_untracked() != next {
            checked.set(next);
        }
    });

    Effect::new(move |_| {
        let value = checked.get();

        if picked.get_untracked() != value {
            set_value(
                values,
                FilterValue::Toggle {
                    id: id.get_value(),
                    value,
                },
            );
        }
    });

    view! {
        <div class="flex items-center justify-between">
            <Label class="text-sm">{label}</Label>
            <Switch checked=checked />
        </div>
    }
}

#[component]
fn TextControl(
    id: String,
    label: String,
    placeholder: String,
    #[prop(into)] current: Signal<Option<FilterValue>>,
    values: RwSignal<Vec<FilterValue>>,
) -> impl IntoView {
    let id = StoredValue::new(id);

    let picked = Signal::derive(move || match current.get() {
        Some(FilterValue::Text { value, .. }) => value,
        _ => String::new(),
    });
    let draft = RwSignal::new(picked.get_untracked());

    Effect::new(move |_| {
        let next = picked.get();
        if draft.with_untracked(|draft| *draft != next) {
            draft.set(next);
        }
    });

    Effect::new(move |_| {
        let value = draft.get();

        if picked.with_untracked(|picked| *picked == value) {
            return;
        }

        if value.is_empty() {
            clear_value(values, &id.get_value());
        } else {
            set_value(
                values,
                FilterValue::Text {
                    id: id.get_value(),
                    value,
                },
            );
        }
    });

    view! {
        <div>
            <Label class="mb-1.5 block text-sm">{label}</Label>
            <Input model=draft attr:placeholder=placeholder />
        </div>
    }
}

#[component]
fn MultiSelectControl(
    id: String,
    label: String,
    options: Vec<SelectOption>,
    supports_exclusion: bool,
    #[prop(into)] current: Signal<Option<FilterValue>>,
    values: RwSignal<Vec<FilterValue>>,
) -> impl IntoView {
    let id = StoredValue::new(id);
    let searchable = options.len() > SEARCH_THRESHOLD;
    let options = StoredValue::new(options);

    let picked = Signal::derive(move || match current.get() {
        Some(FilterValue::MultiSelect {
            included, excluded, ..
        }) => (included, excluded),
        _ => (Vec::new(), Vec::new()),
    });

    let included = Signal::derive(move || picked.get().0);
    let excluded = Signal::derive(move || picked.get().1);

    let apply = move |(included, excluded): (Vec<String>, Vec<String>)| {
        if included.is_empty() && excluded.is_empty() {
            clear_value(values, &id.get_value());
            return;
        }

        set_value(
            values,
            FilterValue::MultiSelect {
                id: id.get_value(),
                included,
                excluded,
            },
        );
    };

    view! {
        <div>
            <Label class="mb-1.5 block text-sm">{label}</Label>

            {if searchable {
                view! {
                    <SearchableMultiSelect
                        options=options.get_value()
                        included=included
                        excluded=excluded
                        supports_exclusion=supports_exclusion
                        on_change=Callback::new(apply)
                    />
                }
                    .into_any()
            } else {
                view! {
                    <div class="flex flex-wrap gap-1.5">
                        {options
                            .get_value()
                            .into_iter()
                            .map(|option| {
                                let option_id = option.id.clone();
                                let state = Signal::derive({
                                    let option_id = option_id.clone();
                                    move || state_of(&included.get(), &excluded.get(), &option_id)
                                });

                                view! {
                                    <button
                                        type="button"
                                        class=move || chip_class(state.get())
                                        on:click=move |_| {
                                            apply(
                                                cycle(
                                                    &included.get_untracked(),
                                                    &excluded.get_untracked(),
                                                    &option_id,
                                                    supports_exclusion,
                                                ),
                                            )
                                        }
                                    >
                                        <Show when=move || state.get() == TriState::Excluded>
                                            <Icon icon=MINUS size="10px" weight=IconWeight::Bold />
                                        </Show>
                                        {option.label.clone()}
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>
                }
                    .into_any()
            }}
        </div>
    }
}
