use leptos::prelude::*;
use phosphor_leptos::{ARROW_LEFT, Icon};

use crate::components::browse::BrowseCard;
use crate::components::browse::in_view::InView;
use crate::components::browse::refresh_button::RefreshButton;
use crate::components::manga::{MangaGrid, MangaGridSkeleton};
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::services::browse::{BrowseSource, PagedList};

#[component]
pub fn SectionView(
    browse: BrowseSource,
    section_id: String,
    list: PagedList,
    on_back: Callback<()>,
) -> impl IntoView {
    let source_id = StoredValue::new(browse.id());
    let title = browse.section_title(section_id);
    let busy = Signal::derive(move || browse.loading.get() || list.loading.get());

    view! {
        <div>
            // The padding lives here rather than on the scroll container, so the
            // bar covers the full width as rows pass under it -- the same
            // arrangement the search toolbar on this route uses.
            <div class="sticky top-0 z-10 flex items-center gap-2 bg-background/95 px-6 pt-6 pb-4 backdrop-blur">
                <Button
                    size=ButtonSize::Icon
                    variant=ButtonVariant::Ghost
                    attr:aria-label="Back to source"
                    on_click=Callback::new(move |_| on_back.run(()))
                >
                    <Icon icon=ARROW_LEFT />
                </Button>

                <h1 class="min-w-0 flex-1 truncate font-bold font-heading text-xl">
                    {move || title.get()}
                </h1>

                <RefreshButton busy=busy on_refresh=Callback::new(move |_| browse.refresh()) />
            </div>

            <div class="px-6 pb-6">
                <Show when=move || list.settled.get() fallback=|| view! { <MangaGridSkeleton /> }>
                    <MangaGrid>
                        {move || {
                            list.items
                                .get()
                                .into_iter()
                                .map(|item| {
                                    view! {
                                        <BrowseCard source_id=source_id.get_value() item=item />
                                    }
                                })
                                .collect_view()
                        }}
                    </MangaGrid>

                    <InView
                        armed=list.wants_more()
                        on_reach=Callback::new(move |_| list.load_more())
                    />

                    <Show when=move || list.loading.get()>
                        <MangaGridSkeleton count=6 />
                    </Show>

                    <Show when=move || !list.has_next.get()>
                        <p class=move || {
                            if list.error.get().is_some() {
                                "py-8 text-center text-destructive text-sm"
                            } else {
                                "py-8 text-center text-muted-foreground text-sm"
                            }
                        }>
                            {move || {
                                list.error.get().unwrap_or_else(|| "End of section".to_owned())
                            }}
                        </p>
                    </Show>
                </Show>
            </div>
        </div>
    }
}
