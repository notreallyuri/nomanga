use leptos::prelude::*;
use nomanga_core::extension::filter::FilterValue;
use phosphor_leptos::{FUNNEL, Icon, X};

use crate::components::browse::filter_panel::FilterPanel;
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::sheet::*;
use crate::components::nc::skeleton::Skeleton;
use crate::services::browse::BrowseSource;

fn encode(values: &[FilterValue]) -> String {
    serde_json::to_string(values).unwrap_or_default()
}

/// The sheet edits a draft and commits it on close, so a half-built filter set
/// does not fire a search for every control the viewer touches.
#[component]
pub fn FilterSheet(
    browse: BrowseSource,
    #[prop(into)] filters: Signal<Vec<FilterValue>>,
    on_change: Callback<Vec<FilterValue>>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let draft = RwSignal::new(filters.get_untracked());

    Effect::new(move |previous: Option<bool>| {
        let now = open.get();

        if now {
            draft.set(filters.get_untracked());
        } else if previous == Some(true) {
            let next = draft.get_untracked();

            if encode(&next) != encode(&filters.get_untracked()) {
                on_change.run(next);
            }
        }

        now
    });

    let count = Signal::derive(move || filters.get().len());

    view! {
        <Sheet open=open>
            <div class="flex items-center gap-1">
                <Show
                    when=move || { count.get() > 0 }
                    fallback=|| {
                        view! {
                            <SheetTrigger variant=ButtonVariant::Outline>
                                <Icon icon=FUNNEL />
                                "Filters"
                            </SheetTrigger>
                        }
                    }
                >
                    <SheetTrigger variant=ButtonVariant::Default>
                        <Icon icon=FUNNEL />
                        {move || format!("Filters ({})", count.get())}
                    </SheetTrigger>
                </Show>

                <Show when=move || { count.get() > 0 }>
                    <Button
                        size=ButtonSize::Icon
                        variant=ButtonVariant::Ghost
                        attr:aria-label="Clear filters"
                        on_click=Callback::new(move |_| on_change.run(Vec::new()))
                    >
                        <Icon icon=X />
                    </Button>
                </Show>
            </div>

            <SheetContent class="w-96 overflow-y-auto">
                <SheetHeader>
                    <SheetTitle>"Filters"</SheetTitle>
                </SheetHeader>

                <div class="p-4">
                    {move || {
                        if let Some(err) = browse.filters_error.get() {
                            return view! { <p class="text-destructive text-sm">{err}</p> }
                                .into_any();
                        }
                        let Some(filters) = browse.filters.get() else {
                            return
                            view! { <Skeleton class="h-64" /> }
                                .into_any();
                        };
                        if filters.is_empty() {
                            return
                            view! {
                                <p class="text-muted-foreground text-sm">
                                    "This source has no filters."
                                </p>
                            }
                                .into_any();
                        }

                        view! { <FilterPanel filters=filters values=draft /> }
                            .into_any()
                    }}
                </div>
            </SheetContent>
        </Sheet>
    }
}
