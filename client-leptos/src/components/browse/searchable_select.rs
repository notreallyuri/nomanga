use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptos::web_sys::{Element, HtmlElement};
use nocomponents::cn;
use nocomponents::deps::leptos_node_ref::AnyNodeRef;
use nocomponents::primitives::command::use_command;
use nocomponents::primitives::popover::use_popover;
use nocomponents::utils::types::Align;
use nomanga_core::extension::common::SelectOption;
use phosphor_leptos::{CARET_UP_DOWN, CHECK, Icon, IconWeight, MINUS, X};

use crate::components::nc::button::ButtonVariant;
use crate::components::nc::command::*;
use crate::components::nc::popover::*;

const TRIGGER_CLASS: &str = "w-full justify-between font-normal normal-case tracking-normal";
const PANEL_CLASS: &str = "w-72 gap-0 py-0";

/// About a third of a second of frames -- long enough for floating-ui to place
/// the panel, short enough that a panel that never opens stops asking.
const FOCUS_ATTEMPTS: u32 = 20;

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

    let label = Signal::derive(move || {
        value.get().and_then(|value| {
            options.with_value(|options| {
                options
                    .iter()
                    .find(|option| option.id == value)
                    .map(|option| option.label.clone())
            })
        })
    });

    view! {
        <Popover>
            <PopoverTrigger variant=ButtonVariant::Outline class=TRIGGER_CLASS>
                <span class=move || {
                    cn!(
                        "truncate", if label.get().is_none() { "text-muted-foreground" } else { "" }
                    )
                }>{move || label.get().unwrap_or_else(|| placeholder.to_owned())}</span>
                <Icon icon=CARET_UP_DOWN attr:class="opacity-50" />
            </PopoverTrigger>

            <PopoverPortal>
                <PopoverContent align=Align::Start class=PANEL_CLASS padded=false>
                    <OptionList
                        options=options
                        on_pick=Callback::new(move |id: String| {
                            let next = (value.get_untracked().as_deref() != Some(id.as_str()))
                                .then_some(id);
                            on_change.run(next);
                        })
                        close_on_pick=true
                        marker=Callback::new(move |id: String| {
                            let picked = value.get() == Some(id);
                            view! {
                                <span class="flex size-4 items-center justify-center">
                                    <Show when=move || picked>
                                        <Icon icon=CHECK size="12px" weight=IconWeight::Bold />
                                    </Show>
                                </span>
                            }
                                .into_any()
                        })
                    />
                </PopoverContent>
            </PopoverPortal>
        </Popover>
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

            <Popover>
                <PopoverTrigger variant=ButtonVariant::Outline class=TRIGGER_CLASS>
                    <span class="text-muted-foreground">
                        {move || {
                            let count = chips.get().len();
                            if count > 0 {
                                format!("{count} selected")
                            } else {
                                "Select\u{2026}".to_owned()
                            }
                        }}
                    </span>
                    <Icon icon=CARET_UP_DOWN attr:class="opacity-50" />
                </PopoverTrigger>

                <PopoverPortal>
                    <PopoverContent align=Align::Start class=PANEL_CLASS padded=false>
                        <OptionList
                            options=options
                            close_on_pick=false
                            on_pick=Callback::new(move |id: String| {
                                let next = cycle(
                                    &included.get_untracked(),
                                    &excluded.get_untracked(),
                                    &id,
                                    supports_exclusion,
                                );
                                on_change.run(next);
                            })
                            marker=Callback::new(move |id: String| {
                                let state = Signal::derive({
                                    let id = id.clone();
                                    move || state_of(&included.get(), &excluded.get(), &id)
                                });
                                view! { <StateBox state=state /> }.into_any()
                            })
                        />
                    </PopoverContent>
                </PopoverPortal>
            </Popover>
        </div>
    }
}

#[component]
fn StateBox(#[prop(into)] state: Signal<TriState>) -> impl IntoView {
    view! {
        <span class=move || {
            cn!(
                "flex size-4 items-center justify-center rounded-sm border",
                match state.get() {
                    TriState::Included => "border-primary bg-primary text-primary-foreground",
                    TriState::Excluded => "border-destructive bg-destructive/10 text-destructive",
                    TriState::Neutral => "border-border",
                },
            )
        }>
            {move || match state.get() {
                TriState::Included => {
                    Some(view! { <Icon icon=CHECK size="12px" weight=IconWeight::Bold /> })
                }
                TriState::Excluded => {
                    Some(view! { <Icon icon=MINUS size="12px" weight=IconWeight::Bold /> })
                }
                TriState::Neutral => None,
            }}
        </span>
    }
}

/// `CommandInput`'s own autofocus fires on the frame the popover is still
/// being measured on, and a `visibility: hidden` element cannot take focus --
/// so the keystrokes would land on the trigger button, whose space bar closes
/// the popover under the viewer. This keeps asking until one lands.
///
/// `alive` and `handle` belong to `FocusSearch`, so closing the popover
/// mid-retry cancels the queued frame instead of chasing a disposed input.
fn focus_search(
    input: AnyNodeRef,
    alive: StoredValue<bool>,
    handle: StoredValue<Option<AnimationFrameRequestHandle>, LocalStorage>,
    remaining: u32,
) {
    if remaining == 0 || alive.try_get_value() != Some(true) {
        return;
    }

    let next = request_animation_frame_with_handle(move || {
        handle.try_set_value(None);

        if alive.try_get_value() != Some(true) {
            return;
        }

        if let Some(node) = input.try_get_untracked().flatten()
            && let Ok(element) = node.dyn_into::<HtmlElement>()
        {
            let _ = element.focus();

            if document()
                .active_element()
                .is_some_and(|active| active == *element.unchecked_ref::<Element>())
            {
                return;
            }
        }

        focus_search(input, alive, handle, remaining - 1);
    });

    if let Ok(next) = next {
        handle.try_set_value(Some(next));
    }
}

#[component]
fn FocusSearch() -> impl IntoView {
    let alive = StoredValue::new(true);
    let handle = StoredValue::new_local(None::<AnimationFrameRequestHandle>);

    on_cleanup(move || {
        alive.try_set_value(false);
        if let Some(Some(pending)) = handle.try_get_value() {
            pending.cancel();
        }
    });

    focus_search(use_command().input_ref, alive, handle, FOCUS_ATTEMPTS);
}

/// The list both controls share. `Command` filters on the item value, so the
/// value is the option's label -- the id is carried to the callback instead.
#[component]
fn OptionList(
    options: StoredValue<Vec<SelectOption>>,
    on_pick: Callback<String>,
    close_on_pick: bool,
    marker: Callback<String, AnyView>,
) -> impl IntoView {
    let ctx = use_popover();

    view! {
        <Command>
            <FocusSearch />
            <CommandInput placeholder="Search\u{2026}" />
            <CommandList>
                <CommandEmpty>"No results."</CommandEmpty>
                {options
                    .get_value()
                    .into_iter()
                    .map(|option| {
                        let id = option.id.clone();
                        let marked = id.clone();

                        view! {
                            <CommandItem
                                value=option.label.clone()
                                on_select=Callback::new(move |_| {
                                    on_pick.run(id.clone());
                                    if close_on_pick {
                                        ctx.close();
                                    }
                                })
                            >
                                {marker.run(marked.clone())}
                                {option.label.clone()}
                            </CommandItem>
                        }
                    })
                    .collect_view()}
            </CommandList>
        </Command>
    }
}
