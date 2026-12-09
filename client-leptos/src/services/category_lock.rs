use leptos::prelude::*;
use nomanga_dto::settings::system::{CategoryLockSession, SystemSettings};
use std::collections::HashSet;
use std::time::Duration;
use wasm_bindgen::prelude::*;

use crate::services::settings::SettingsStore;

const ACTIVITY_EVENTS: [&str; 3] = ["pointerdown", "keydown", "wheel"];
const IDLE_CHECK: Duration = Duration::from_secs(15);

/// Which locked categories the user has opened this session. Distinct from
/// `debug::LibraryLock`, which is about whether a password exists at all — this
/// is the in-memory "already answered for it" set, and it is deliberately never
/// persisted.
#[derive(Clone, Copy)]
pub struct CategoryLock {
    unlocked: RwSignal<HashSet<String>>,
    last_activity: RwSignal<f64>,
}

impl CategoryLock {
    pub fn provide() -> Self {
        let lock = Self {
            unlocked: RwSignal::new(HashSet::new()),
            last_activity: RwSignal::new(now()),
        };

        provide_context(lock);
        lock
    }

    pub fn expect() -> Self {
        expect_context::<Self>()
    }

    pub fn is_unlocked(&self, category_id: Signal<Option<String>>) -> Signal<bool> {
        let unlocked = self.unlocked;
        Signal::derive(move || {
            category_id.with(|id| match id {
                Some(id) => unlocked.with(|set| set.contains(id)),
                None => false,
            })
        })
    }

    pub fn unlock(&self, category_id: String) {
        self.unlocked.update(|set| {
            set.insert(category_id);
        });
        self.last_activity.set(now());
    }

    pub fn lock(&self, category_id: &str) {
        self.unlocked.update(|set| {
            set.remove(category_id);
        });
    }

    pub fn lock_all(&self) {
        if self.unlocked.with_untracked(|set| set.is_empty()) {
            return;
        }

        self.unlocked.update(|set| set.clear());
    }

    pub fn touch(&self) {
        self.last_activity.update_untracked(|at| *at = now());
    }

    fn idle_for(&self) -> f64 {
        now() - self.last_activity.get_untracked()
    }

    /// The idle half of `IdleTimeout`. Called once from the app root rather
    /// than from the library screen, so time spent elsewhere in the app still
    /// counts as time away, and walking back to the library does not restart
    /// the clock.
    ///
    /// Activity is recorded whatever the policy: switching to `IdleTimeout`
    /// would otherwise measure idleness from whenever a category was last
    /// unlocked, and lock it on the spot.
    pub fn start_idle_watcher(&self, system: Signal<SystemSettings>) {
        let lock = *self;

        if let Some(window) = leptos::web_sys::window() {
            let touch = StoredValue::new_local(Closure::<dyn FnMut()>::new(move || lock.touch()));

            touch.with_value(|touch| {
                for event in ACTIVITY_EVENTS {
                    let _ = window
                        .add_event_listener_with_callback(event, touch.as_ref().unchecked_ref());
                }
            });

            on_cleanup(move || {
                touch.try_with_value(|touch| {
                    for event in ACTIVITY_EVENTS {
                        let _ = window.remove_event_listener_with_callback(
                            event,
                            touch.as_ref().unchecked_ref(),
                        );
                    }
                });
            });
        }

        let policy = lock_policy(system);

        Effect::new(move |_| {
            let (session, idle_minutes) = policy.get();

            if session != CategoryLockSession::IdleTimeout {
                return;
            }

            let idle_ms = idle_window_ms(idle_minutes);

            // A shorter window can already be past; no point waiting a tick.
            if lock.idle_for() >= idle_ms {
                lock.lock_all();
            }

            let timer = set_interval_with_handle(
                move || {
                    if lock.idle_for() >= idle_ms {
                        lock.lock_all();
                    }
                },
                IDLE_CHECK,
            );

            if let Ok(timer) = timer {
                on_cleanup(move || timer.clear());
            }
        });
    }

    /// The library screen's half of the session policies. `UntilAppCloses`
    /// needs nothing — the set dies with the page — and the idle timer itself
    /// runs from the root, see `start_idle_watcher`.
    pub fn start_session(&self, system: Signal<SystemSettings>, active: Signal<Option<String>>) {
        let lock = *self;

        // Coming back after an idle gap has to find the categories locked
        // before the first listing goes out, not up to a tick later.
        let (session, idle_minutes) = system.with_untracked(|system| {
            (
                system.category_lock_session,
                system.category_lock_idle_minutes,
            )
        });
        if session == CategoryLockSession::IdleTimeout
            && lock.idle_for() >= idle_window_ms(idle_minutes)
        {
            lock.lock_all();
        }

        let policy = lock_policy(system);

        // Leaving the category counts as closing it, and so does switching to
        // another one.
        Effect::new(move |previous: Option<Option<String>>| {
            let current = active.get();

            if policy.get().0 == CategoryLockSession::UntilLeave
                && previous.is_some_and(|previous| previous != current)
            {
                lock.lock_all();
            }

            current
        });

        // Leaving the library altogether closes whatever was open too. Read off
        // the root store: `system` may be derived under this screen's owner,
        // which is being torn down as this runs.
        let settings = SettingsStore::expect().settings;
        on_cleanup(move || {
            let until_leave = settings
                .try_with_untracked(|settings| {
                    settings.as_ref().is_some_and(|settings| {
                        settings.system.category_lock_session == CategoryLockSession::UntilLeave
                    })
                })
                .unwrap_or(false);

            if until_leave {
                lock.lock_all();
            }
        });
    }
}

/// Only the two fields that matter: the whole struct changes with every system
/// setting, and each change would restart the idle check.
fn lock_policy(system: Signal<SystemSettings>) -> Memo<(CategoryLockSession, u32)> {
    Memo::new(move |_| {
        system.with(|system| {
            (
                system.category_lock_session,
                system.category_lock_idle_minutes,
            )
        })
    })
}

fn idle_window_ms(idle_minutes: u32) -> f64 {
    f64::from(idle_minutes.max(1)) * 60_000.0
}

pub fn lock_session_label(session: CategoryLockSession) -> &'static str {
    match session {
        CategoryLockSession::UntilAppCloses => "Until the app closes",
        CategoryLockSession::UntilLeave => "Until I leave the category",
        CategoryLockSession::IdleTimeout => "After a period of inactivity",
    }
}

fn now() -> f64 {
    js_sys::Date::now()
}
