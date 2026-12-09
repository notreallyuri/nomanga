use leptos::prelude::*;
use nocomponents::cn;

use crate::components::nc::badge::{Badge, BadgeVariant};
use crate::components::nc::progress::Progress;

/// The scrolling middle of a progress dialog. Fixed height rather than
/// content-sized: a queue that empties as it runs would otherwise resize the
/// dialog under the pointer.
#[component]
pub fn DialogBody(
    #[prop(optional, into)] class: Signal<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <div class=move || {
            cn!("-mx-1 h-80 max-h-[55vh] min-w-0 overflow-y-auto px-1", class.get())
        }>{children()}</div>
    }
}

#[derive(Clone)]
pub struct Stat {
    pub label: &'static str,
    pub count: usize,
    pub variant: BadgeVariant,
}

impl Stat {
    pub fn new(label: &'static str, count: usize) -> Self {
        Self {
            label,
            count,
            variant: BadgeVariant::Secondary,
        }
    }

    pub fn destructive(label: &'static str, count: usize) -> Self {
        Self {
            label,
            count,
            variant: BadgeVariant::Destructive,
        }
    }
}

/// A zero is not a stat -- the chips say what there is, not what there isn't.
#[component]
pub fn StatChips(#[prop(into)] stats: Signal<Vec<Stat>>) -> impl IntoView {
    let shown = Signal::derive(move || {
        stats
            .get()
            .into_iter()
            .filter(|stat| stat.count > 0)
            .collect::<Vec<_>>()
    });

    view! {
        <Show when=move || !shown.get().is_empty()>
            <div class="flex flex-wrap items-center gap-1.5">
                {move || {
                    shown
                        .get()
                        .into_iter()
                        .map(|stat| {
                            view! {
                                <Badge variant=stat.variant>
                                    <span class="tabular-nums">{stat.count}</span>
                                    {stat.label}
                                </Badge>
                            }
                        })
                        .collect_view()
                }}
            </div>
        </Show>
    }
}

#[component]
pub fn HeadlineProgress(
    #[prop(into)] label: Signal<String>,
    #[prop(optional, into)] detail: Signal<String>,
    #[prop(into)] percent: Signal<u32>,
) -> impl IntoView {
    view! {
        <div class="min-w-0 space-y-1.5">
            <div class="flex items-center gap-2 text-xs">
                <span class="min-w-0 flex-1 truncate text-muted-foreground">{move || label.get()}</span>
                <span class="shrink-0 tabular-nums">
                    {move || {
                        let detail = detail.get();
                        let lead = if detail.is_empty() {
                            String::new()
                        } else {
                            format!("{detail} \u{b7} ")
                        };
                        format!("{lead}{}%", percent.get())
                    }}
                </span>
            </div>
            <Progress value=Signal::derive(move || Some(percent.get() as f64)) />
        </div>
    }
}

#[component]
pub fn EmptyState(
    icon: AnyView,
    #[prop(into)] title: String,
    #[prop(into)] body: String,
    #[prop(optional)] action: Option<ChildrenFn>,
) -> impl IntoView {
    let action = StoredValue::new(action);

    view! {
        <div class="flex h-full flex-col items-center justify-center gap-2 text-center">
            <span class="text-muted-foreground">{icon}</span>
            <p class="font-medium text-sm">{title}</p>
            <p class="max-w-xs text-muted-foreground text-xs">{body}</p>
            {move || {
                action
                    .with_value(|action| {
                        action.as_ref().map(|action| view! { <div class="mt-1">{action()}</div> })
                    })
            }}
        </div>
    }
}
