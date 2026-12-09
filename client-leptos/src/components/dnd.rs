use leptos::prelude::*;
use nocomponents::primitives::drag::{Drag, DragPoint, use_drag};
use nocomponents::primitives::floating::FloatingPortal;
use phosphor_leptos::{DOTS_SIX_VERTICAL, Icon};

/// How far the pointer has to travel before a press becomes a drag. Below it the
/// press is a click, and a click has to survive the shake of pressing a button.
const MOVE_THRESHOLD: f64 = 4.0;

/// A picture of the held entry, taken at the press. Static on purpose: it stands
/// still for the second the gesture lasts, and the live entry it was copied from
/// is right there in the list reordering underneath it.
#[derive(Clone)]
struct Ghost {
    html: String,
    width: f64,
    height: f64,
    /// Where inside the entry the pointer took hold, so the copy sits under the
    /// cursor exactly where the original was grabbed rather than by a corner.
    grab_x: f64,
    grab_y: f64,
}

/// What a press captured, held until the pointer moves far enough to mean it.
#[derive(Clone)]
struct Pressed {
    id: String,
    ghost: Ghost,
}

fn move_to(
    stored: Signal<Vec<String>>,
    live: RwSignal<Option<Vec<String>>>,
    dragging: RwSignal<Option<String>>,
    target: &str,
) {
    let Some(held) = dragging.get_untracked() else {
        return;
    };
    if held == target {
        return;
    }

    let mut order = live
        .get_untracked()
        .unwrap_or_else(|| stored.get_untracked());

    let Some(from) = order.iter().position(|id| *id == held) else {
        return;
    };
    let Some(to) = order.iter().position(|id| id == target) else {
        return;
    };

    let id = order.remove(from);
    order.insert(to, id);
    live.set(Some(order));
}

/// Pointer-driven sort for a list or grid of ids.
///
/// Never touches the DOM to reorder: a move is a hit test plus a write to
/// `live`, and the caller re-renders from [`Sortable::order`]. That is what
/// keeps it out of a fight with the framework over the same nodes, which is the
/// failure mode of wrapping a JS drag library.
///
/// What does leave the flow is the copy that follows the cursor -- rendered into
/// a portal, above everything, and `pointer-events: none` so the hit test finds
/// the entry underneath rather than the copy itself.
#[derive(Clone, Copy)]
pub struct Sortable {
    stored: Signal<Vec<String>>,
    live: RwSignal<Option<Vec<String>>>,
    dragging: RwSignal<Option<String>>,
    ghost: RwSignal<Option<Ghost>>,
    pointer: RwSignal<(f64, f64)>,
    /// What the press landed on, measured while the entry was still in place.
    pressed: StoredValue<Option<Pressed>, LocalStorage>,
    drag: Drag,
    on_commit: Callback<Vec<String>>,
}

/// The gesture belongs to the list, not to the grip that starts it. A reorder
/// re-renders every row, which unmounts the grip being held -- and `use_drag`
/// takes its window listeners off on unmount, so a gesture owned by the grip
/// would die silently the first time the list moved under it, leaving the copy
/// stranded under the cursor.
impl Sortable {
    pub fn new(stored: Signal<Vec<String>>, on_commit: Callback<Vec<String>>) -> Self {
        let live = RwSignal::new(None::<Vec<String>>);
        let dragging = RwSignal::new(None::<String>);
        let ghost = RwSignal::new(None::<Ghost>);
        let pointer = RwSignal::new((0.0, 0.0));
        let pressed = StoredValue::new_local(None::<Pressed>);

        let sortable = |drag| Sortable {
            stored,
            live,
            dragging,
            ghost,
            pointer,
            pressed,
            drag,
            on_commit,
        };

        let track = move |point: DragPoint| {
            pointer.set((point.client_x, point.client_y));

            // A drag begins on the first move past the threshold, not on the
            // press. Any earlier and a plain click on the grip would lift the
            // entry out of the list.
            if dragging.get_untracked().is_none() {
                if point.dx.abs().max(point.dy.abs()) < MOVE_THRESHOLD {
                    return;
                }

                let Some(held) = pressed.get_value() else {
                    return;
                };

                ghost.set(Some(held.ghost));
                dragging.set(Some(held.id));
            }

            // A document hit test, not stored rects: the entry under the pointer
            // is whatever the document says it is, so this works for a grid and
            // a list alike, and keeps up as the list reorders underneath.
            let Some(under) =
                document().element_from_point(point.client_x as f32, point.client_y as f32)
            else {
                return;
            };

            if let Ok(Some(entry)) = under.closest("[data-sortable-id]")
                && let Some(target) = entry.get_attribute("data-sortable-id")
            {
                move_to(stored, live, dragging, &target);
            }
        };

        let drag = use_drag(track).on_end(move |_| {
            pressed.set_value(None);

            if dragging.get_untracked().is_some()
                && let Some(order) = live.get_untracked()
            {
                on_commit.run(order);
            }

            dragging.set(None);
            live.set(None);
            ghost.set(None);
        });

        sortable(drag)
    }

    /// The live order while a drag is in flight, the stored one otherwise.
    pub fn order(&self) -> Signal<Vec<String>> {
        let stored = self.stored;
        let live = self.live;
        Signal::derive(move || live.get().unwrap_or_else(move || stored.get()))
    }

    pub fn is_dragging(&self, id: &str) -> bool {
        self.dragging.get().as_deref() == Some(id)
    }

    fn nudge(&self, id: &str, delta: isize) {
        let mut order = self.stored.get_untracked();
        let Some(from) = order.iter().position(|listed| listed == id) else {
            return;
        };

        let to = (from as isize + delta).clamp(0, order.len() as isize - 1) as usize;
        if to == from {
            return;
        }

        let held = order.remove(from);
        order.insert(to, held);
        self.on_commit.run(order);
    }
}

/// Wraps one sortable entry. Carries the attribute the hit test looks for.
#[component]
pub fn SortableItem(
    sortable: Sortable,
    id: String,
    #[prop(optional, into)] class: String,
    #[prop(optional, into)] dragging_class: String,
    children: Children,
) -> impl IntoView {
    let held_id = id.clone();
    let held = Signal::derive(move || sortable.is_dragging(&held_id));

    let class = StoredValue::new(class);

    // The entry left behind is the gap the copy came out of, so it reads as a
    // placeholder rather than as a second live card.
    let dragging_class = StoredValue::new(if dragging_class.is_empty() {
        "opacity-30".to_owned()
    } else {
        dragging_class
    });

    let held_id = StoredValue::new(id.clone());

    view! {
        <div
            data-sortable-id=id
            class=move || {
                if held.get() {
                    format!("{} {}", class.get_value(), dragging_class.get_value())
                } else {
                    class.get_value()
                }
            }
        >
            {children()}
        </div>

        <DragOverlay sortable=sortable id=held_id />
    }
}

/// The grip. Sits beside the content rather than wrapping it, so a card that is
/// also a link keeps its plain click.
#[component]
pub fn SortableHandle(
    sortable: Sortable,
    id: String,
    #[prop(into)] label: String,
    #[prop(optional, into)] class: String,
) -> impl IntoView {
    let id = StoredValue::new(id);
    let class = StoredValue::new(if class.is_empty() {
        "flex w-6 cursor-grab touch-none items-center justify-center rounded-sm text-muted-foreground outline-none focus-visible:ring-2 focus-visible:ring-ring active:cursor-grabbing".to_owned()
    } else {
        class
    });

    // Measured and copied at the press, while the entry is still whole and in
    // place. By the time the gesture decides this is a drag, the list may have
    // moved and this grip may not even be mounted any more.
    let press = move |ev: leptos::ev::PointerEvent| {
        if ev.button() != 0 {
            return;
        }

        ev.prevent_default();

        let held = id.get_value();
        let entry = document()
            .query_selector(&format!("[data-sortable-id=\"{held}\"]"))
            .ok()
            .flatten();

        sortable.pressed.set_value(entry.map(|entry| {
            let rect = entry.get_bounding_client_rect();
            Pressed {
                id: held,
                ghost: Ghost {
                    html: entry.outer_html(),
                    width: rect.width(),
                    height: rect.height(),
                    grab_x: f64::from(ev.client_x()) - rect.left(),
                    grab_y: f64::from(ev.client_y()) - rect.top(),
                },
            }
        }));

        sortable.drag.start(&ev);
    };

    view! {
        <button
            type="button"
            aria-label=label
            class=move || class.get_value()
            on:pointerdown=press
            on:keydown=move |ev: leptos::ev::KeyboardEvent| {
                let delta = match ev.key().as_str() {
                    "ArrowLeft" | "ArrowUp" => -1,
                    "ArrowRight" | "ArrowDown" => 1,
                    _ => return,
                };
                ev.prevent_default();
                sortable.nudge(&id.get_value(), delta);
            }
        >
            <Icon icon=DOTS_SIX_VERTICAL size="16px" />
        </button>
    }
}

/// The copy under the cursor. Portalled out of the list so no ancestor's
/// `overflow` can clip it -- a source card sits inside a scrolling grid, and a
/// card dragged to the edge would otherwise be cut in half.
#[component]
fn DragOverlay(sortable: Sortable, id: StoredValue<String>) -> impl IntoView {
    // Every entry has a handle and every handle has one of these, so it has to
    // be the held entry's own that draws -- otherwise a drag would stack one
    // copy per row.
    let mine = Signal::derive(move || {
        sortable.is_dragging(&id.get_value()) && sortable.ghost.with(Option::is_some)
    });

    view! {
        <Show when=move || mine.get()>
            <FloatingPortal>
                {move || {
                    let Some(ghost) = sortable.ghost.get() else {
                        return ().into_any();
                    };

                    let (x, y) = sortable.pointer.get();

                    view! {
                        <div
                            aria-hidden="true"
                            inner_html=ghost.html.clone()
                            style=format!(
                                "position: fixed; left: 0; top: 0; width: {}px; height: {}px; \
                                 transform: translate3d({}px, {}px, 0) scale(1.03); \
                                 pointer-events: none; z-index: 60; will-change: transform; \
                                 cursor: grabbing;",
                                ghost.width,
                                ghost.height,
                                x - ghost.grab_x,
                                y - ghost.grab_y,
                            )
                            // A surface of its own: a row that draws no
                            // background of its own -- a category, a plain list
                            // item -- would otherwise lift off as bare text and
                            // icons floating over the page.
                            class="rounded-lg bg-popover px-1 opacity-95 shadow-2xl shadow-black/40 ring-1 ring-foreground/10"
                        />
                    }
                        .into_any()
                }}
            </FloatingPortal>
        </Show>
    }
}
