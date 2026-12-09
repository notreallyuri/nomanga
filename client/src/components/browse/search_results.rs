use leptos::prelude::*;

use crate::components::browse::BrowseCard;
use crate::components::browse::in_view::InView;
use crate::components::manga::{MangaGrid, MangaGridSkeleton};
use crate::services::browse::PagedList;

#[component]
pub fn SearchResults(source_id: String, list: PagedList, query: String) -> impl IntoView {
    let source_id = StoredValue::new(source_id);
    let query = StoredValue::new(query);

    view! {
        <Show when=move || list.settled.get() fallback=|| view! { <MangaGridSkeleton /> }>
            {move || {
                if let Some(err) = list.error.get() {
                    if list.items.with(Vec::is_empty) {
                        return view! { <p class="text-destructive">{err}</p> }.into_any();
                    }
                }
                if list.items.with(Vec::is_empty) {
                    return
                    view! {
                        <p class="py-16 text-center text-muted-foreground">
                            {format!("No results for \u{201c}{}\u{201d}.", query.get_value())}
                        </p>
                    }
                        .into_any();
                }

                view! {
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
                        <p class="py-8 text-center text-muted-foreground text-sm">
                            {move || {
                                list.error.get().unwrap_or_else(|| "End of results".to_owned())
                            }}
                        </p>
                    </Show>
                }
                    .into_any()
            }}
        </Show>
    }
}
