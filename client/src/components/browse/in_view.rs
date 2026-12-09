use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptos::wasm_bindgen::prelude::Closure;
use leptos::web_sys::{IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit};
use nocomponents::deps::leptos_node_ref::AnyNodeRef;

/// A zero-height marker at the end of a list that asks for the next page when
/// it comes into view.
///
/// `armed` is read reactively rather than checked once at the crossing: a
/// sentinel that stays visible after a short page lands never crosses again, so
/// arming it after the load is what pulls the page after that.
#[component]
pub fn InView(
    #[prop(into)] armed: Signal<bool>,
    on_reach: Callback<()>,
    #[prop(default = "400px")] root_margin: &'static str,
) -> impl IntoView {
    let node = AnyNodeRef::new();
    let visible = RwSignal::new(false);

    Effect::new(move |_| {
        let Some(element) = node.get() else {
            return;
        };

        let callback = Closure::<dyn FnMut(js_sys::Array)>::new(move |entries: js_sys::Array| {
            let intersecting = entries.iter().any(|entry| {
                entry
                    .dyn_into::<IntersectionObserverEntry>()
                    .is_ok_and(|entry| entry.is_intersecting())
            });

            visible.set(intersecting);
        });

        let options = IntersectionObserverInit::new();
        options.set_root_margin(root_margin);

        let Ok(observer) =
            IntersectionObserver::new_with_options(callback.as_ref().unchecked_ref(), &options)
        else {
            return;
        };

        observer.observe(&element);

        let live = StoredValue::new_local(Some((observer, callback)));

        on_cleanup(move || {
            live.update_value(|slot| {
                if let Some((observer, callback)) = slot.take() {
                    observer.disconnect();
                    drop(callback);
                }
            });
        });
    });

    Effect::new(move |_| {
        if visible.get() && armed.get() {
            on_reach.run(());
        }
    });

    view! { <div node_ref=node class="h-px" /> }
}
