use leptos::children::ViewFn;
use leptos::prelude::*;
use leptos::text_prop::TextProp;
use nocomponents::cn;
use phosphor_leptos::{CHECK, Icon, IconWeight};

use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::label::Label;
use crate::components::nc::select::*;
use crate::components::nc::slider::Slider;
use crate::components::nc::switch::Switch;

#[component]
pub fn SettingGroup(#[prop(optional, into)] title: TextProp, children: Children) -> impl IntoView {
    let title = Signal::derive(move || title.get().to_string());

    view! {
        <section class="mb-8">
            <Show when=move || !title.get().is_empty()>
                <h2 class="mb-1 font-heading font-semibold text-muted-foreground text-sm uppercase tracking-wide">
                    {move || title.get()}
                </h2>
            </Show>
            <div class="divide-y divide-border">{children()}</div>
        </section>
    }
}

#[component]
pub fn SettingRow(
    #[prop(into)] label: TextProp,
    #[prop(optional, into)] description: TextProp,
    children: Children,
) -> impl IntoView {
    let label = Signal::derive(move || label.get().to_string());
    let description = Signal::derive(move || description.get().to_string());

    view! {
        <div class="flex items-center justify-between gap-6 py-4">
            <div class="min-w-0">
                <Label class="font-medium text-sm">{move || label.get()}</Label>
                <Show when=move || !description.get().is_empty()>
                    <p class="mt-0.5 text-muted-foreground text-xs">
                        {move || description.get()}
                    </p>
                </Show>
            </div>
            <div class="shrink-0">{children()}</div>
        </div>
    }
}

#[component]
pub fn SettingAction(
    #[prop(into)] label: TextProp,
    #[prop(optional, into)] description: TextProp,
    #[prop(into)] action_label: TextProp,
    #[prop(into)] on_action: Callback<()>,
    #[prop(optional, into)] disabled: Signal<bool>,
) -> impl IntoView {
    let action_label = Signal::derive(move || action_label.get().to_string());

    view! {
        <SettingRow label=label description=description>
            <Button
                size=ButtonSize::Sm
                variant=ButtonVariant::Outline
                disabled=disabled
                on_click=Callback::new(move |_| on_action.run(()))
            >
                {move || action_label.get()}
            </Button>
        </SettingRow>
    }
}

#[component]
pub fn SettingSwitch(
    #[prop(into)] label: TextProp,
    #[prop(optional, into)] description: TextProp,
    #[prop(into)] checked: RwSignal<bool>,
    #[prop(optional, into)] disabled: Signal<bool>,
) -> impl IntoView {
    view! {
        <SettingRow label=label description=description>
            <Switch checked=checked disabled=disabled />
        </SettingRow>
    }
}

/// The slider speaks in a vector of `f64`, one entry per thumb; a setting is a
/// single `f32`. The two are mirrored with the usual guarded pair, so an
/// external write -- a restored backup, say -- moves the thumb too.
#[component]
pub fn SettingSlider(
    #[prop(into)] label: TextProp,
    #[prop(optional, into)] description: TextProp,
    #[prop(into)] value: RwSignal<f32>,
    min: f32,
    max: f32,
    step: f32,
    #[prop(into)] format: Callback<f32, String>,
) -> impl IntoView {
    let thumb = RwSignal::new(vec![value.get_untracked() as f64]);

    let current = move |values: &[f64]| values.first().copied().unwrap_or(min as f64) as f32;

    Effect::new(move |_| {
        let next = thumb.with(|values| current(values));
        if value.get_untracked() != next {
            value.set(next);
        }
    });

    Effect::new(move |_| {
        let next = value.get();
        if thumb.with_untracked(|values| current(values)) != next {
            thumb.set(vec![next as f64]);
        }
    });

    view! {
        <SettingRow label=label description=description>
            <div class="flex w-56 items-center gap-3">
                <Slider
                    class="flex-1"
                    min=min as f64
                    max=max as f64
                    step=step as f64
                    value=thumb
                />
                <span class="w-16 shrink-0 text-right text-muted-foreground text-xs tabular-nums">
                    {move || format.run(value.get())}
                </span>
            </div>
        </SettingRow>
    }
}

#[component]
pub fn SettingSelect(
    #[prop(into)] label: TextProp,
    #[prop(optional, into)] description: TextProp,
    #[prop(into)] value: RwSignal<Option<String>>,
    options: Vec<(&'static str, &'static str)>,
) -> impl IntoView {
    let options = StoredValue::new(options);

    view! {
        <SettingRow label=label description=description>
            <div class="w-44">
                <Select value=value>
                    <SelectTrigger>
                        <SelectValue placeholder="Select">
                            {move || {
                                let current = value.get();
                                options
                                    .with_value(|opts| {
                                        current
                                            .and_then(|current| {
                                                opts.iter()
                                                    .find(|(value, _)| *value == current)
                                                    .map(|(_, label)| *label)
                                            })
                                            .unwrap_or("Select")
                                    })
                            }}
                        </SelectValue>
                    </SelectTrigger>
                    <SelectPortal>
                        <SelectContent>
                            {options
                                .get_value()
                                .into_iter()
                                .map(|(value, label)| {
                                    view! { <SelectItem value=value>{label}</SelectItem> }
                                })
                                .collect_view()}
                        </SelectContent>
                    </SelectPortal>
                </Select>
            </div>
        </SettingRow>
    }
}

pub struct VisualOption {
    pub value: &'static str,
    pub label: &'static str,
    pub preview: ViewFn,
}

#[component]
pub fn VisualOptions(
    #[prop(into)] label: TextProp,
    #[prop(optional, into)] description: TextProp,
    #[prop(into)] value: Signal<&'static str>,
    #[prop(into)] on_change: Callback<&'static str>,
    options: Vec<VisualOption>,
) -> impl IntoView {
    let label = Signal::derive(move || label.get().to_string());
    let description = Signal::derive(move || description.get().to_string());

    view! {
        <div class="py-4">
            <div class="mb-3">
                <p class="font-medium text-sm">{move || label.get()}</p>
                <Show when=move || !description.get().is_empty()>
                    <p class="mt-0.5 text-muted-foreground text-xs">
                        {move || description.get()}
                    </p>
                </Show>
            </div>
            <div class="flex flex-wrap gap-2.5">
                {options
                    .into_iter()
                    .map(|option| {
                        let active = Signal::derive(move || value.get() == option.value);
                        let preview = option.preview;
                        view! {
                            <button
                                type="button"
                                aria-label=option.label
                                aria-pressed=move || active.get().to_string()
                                class=move || {
                                    cn!(
                                        "group relative block w-32 shrink-0 rounded-lg border p-1.5 text-left outline-none transition-all focus-visible:ring-2 focus-visible:ring-ring",
                                        if active.get() {
                                            "border-primary ring-2 ring-primary/30"
                                        } else {
                                            "border-border hover:border-foreground/30"
                                        },
                                    )
                                }
                                on:click=move |_| on_change.run(option.value)
                            >
                                <div class="flex flex-col gap-1.5">
                                    <div class="overflow-hidden rounded-md ring-1 ring-border/60">
                                        {preview.run()}
                                    </div>
                                    <span class="font-medium text-xs">{option.label}</span>
                                </div>
                                <Show when=move || active.get()>
                                    <span class="absolute top-2.5 right-2.5 flex size-4 items-center justify-center rounded-full bg-primary text-primary-foreground">
                                        <Icon icon=CHECK size="11px" weight=IconWeight::Bold />
                                    </span>
                                </Show>
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
        </div>
    }
}
