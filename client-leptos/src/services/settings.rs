use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_dto::settings::{Settings, appearance::AppearanceSettings, system::SystemSettings};
use serde_json::json;
use std::time::Duration;

use crate::services::ipc;

pub use nomanga_dto::settings::sidebar::MAX_PINNED_SOURCES;

const SAVE_DEBOUNCE: Duration = Duration::from_millis(150);

/// Keeps one `save_settings` in the air at a time. Every save carries the whole
/// document, so two that landed out of order would leave the older one on disk.
#[derive(Default)]
struct SaveQueue {
    /// Counts edits, so a save can tell whether it is still the latest word.
    revision: u64,
    in_flight: bool,
    /// Asked for while one was in flight; the next one covers it.
    dirty: bool,
}

#[derive(Debug, PartialEq)]
enum Settled {
    Again,
    Idle,
    RollBack,
}

impl SaveQueue {
    fn edited(&mut self) {
        self.revision += 1;
    }

    /// Whether the caller is the one to start saving.
    fn request(&mut self) -> bool {
        if self.in_flight {
            self.dirty = true;
            return false;
        }

        self.in_flight = true;
        true
    }

    fn begin(&mut self) -> u64 {
        self.dirty = false;
        self.revision
    }

    /// A failure only undoes the edit when nothing newer is waiting to be saved
    /// on top of it.
    fn settle(&mut self, sent: u64, saved: bool) -> Settled {
        if self.dirty {
            return Settled::Again;
        }

        self.in_flight = false;

        if saved || self.revision != sent {
            Settled::Idle
        } else {
            Settled::RollBack
        }
    }
}

#[derive(Clone, Copy)]
enum Persist {
    Now,
    Debounced,
}

#[derive(Clone, Copy)]
pub struct SettingsStore {
    pub settings: RwSignal<Option<Settings>>,
    /// What the backend is known to hold, which is what a failed save returns to.
    saved: StoredValue<Option<Settings>>,
    queue: StoredValue<SaveQueue>,
    pending: StoredValue<Option<TimeoutHandle>>,
    pub error: RwSignal<Option<String>>,
}

impl SettingsStore {
    pub fn provide() -> Self {
        let store = Self {
            settings: RwSignal::new(None),
            saved: StoredValue::new(None),
            queue: StoredValue::new(SaveQueue::default()),
            pending: StoredValue::new(None),
            error: RwSignal::new(None),
        };

        spawn_local(async move {
            match ipc::call::<Settings>("get_settings", json!({})).await {
                Ok(settings) => {
                    store.saved.set_value(Some(settings.clone()));
                    store.settings.set(Some(settings));
                }
                Err(err) => store.error.set(Some(err)),
            }
        });

        provide_context(store);
        store
    }

    pub fn expect() -> Self {
        expect_context::<Self>()
    }

    pub fn loaded(&self) -> Signal<bool> {
        let settings = self.settings;
        Signal::derive(move || settings.with(Option::is_some))
    }

    pub fn appearance(&self) -> Signal<AppearanceSettings> {
        let settings = self.settings;
        Signal::derive(move || {
            settings.with(|s| s.as_ref().map(|s| s.appearance.clone()).unwrap_or_default())
        })
    }

    pub fn system(&self) -> Signal<SystemSettings> {
        let settings = self.settings;
        Signal::derive(move || {
            settings.with(|s| s.as_ref().map(|s| s.system.clone()).unwrap_or_default())
        })
    }

    /// A two-way handle on one field, for the `nc` components that want an `RwSignal`.
    /// The guards are what keep the two effects from driving each other in a loop.
    pub fn bind<T>(&self, read: fn(&Settings) -> T, write: fn(&mut Settings, T)) -> RwSignal<T>
    where
        T: PartialEq + Clone + Send + Sync + 'static,
    {
        self.bind_with(read, write, Persist::Now)
    }

    /// For a control that is dragged: the app follows every step, the disk only
    /// hears about it once the drag pauses.
    pub fn bind_debounced<T>(
        &self,
        read: fn(&Settings) -> T,
        write: fn(&mut Settings, T),
    ) -> RwSignal<T>
    where
        T: PartialEq + Clone + Send + Sync + 'static,
    {
        self.bind_with(read, write, Persist::Debounced)
    }

    fn bind_with<T>(
        &self,
        read: fn(&Settings) -> T,
        write: fn(&mut Settings, T),
        persist: Persist,
    ) -> RwSignal<T>
    where
        T: PartialEq + Clone + Send + Sync + 'static,
    {
        let store = *self;
        let current = Signal::derive(move || store.settings.with(|s| s.as_ref().map(read)));
        let local = RwSignal::new(
            current
                .get_untracked()
                .unwrap_or_else(|| read(&Settings::default())),
        );

        Effect::new(move |_| {
            if let Some(next) = current.get() {
                if local.get_untracked() != next {
                    local.set(next);
                }
            }
        });

        Effect::new(move |_| {
            let next = local.get();
            if current.get_untracked().is_some_and(|now| now != next) {
                store.apply(move |s| write(s, next), persist);
            }
        });

        local
    }

    /// The same, for a `Select` — which speaks `Option<String>`.
    pub fn bind_text(
        &self,
        read: fn(&Settings) -> &'static str,
        write: fn(&mut Settings, &str),
    ) -> RwSignal<Option<String>> {
        let store = *self;
        let current = Signal::derive(move || store.settings.with(|s| s.as_ref().map(read)));
        let local = RwSignal::new(Some(
            current
                .get_untracked()
                .unwrap_or_else(|| read(&Settings::default()))
                .to_owned(),
        ));

        Effect::new(move |_| {
            if let Some(next) = current.get() {
                if local.get_untracked().as_deref() != Some(next) {
                    local.set(Some(next.to_owned()));
                }
            }
        });

        Effect::new(move |_| {
            let Some(next) = local.get() else { return };
            if current.get_untracked().is_some_and(|now| now != next) {
                store.update(move |s| write(s, &next));
            }
        });

        local
    }

    pub fn pinned_sources(&self) -> Signal<Vec<String>> {
        let settings = self.settings;
        Signal::derive(move || {
            settings.with(|s| {
                s.as_ref()
                    .map(|s| s.sidebar.pinned_sources.clone())
                    .unwrap_or_default()
            })
        })
    }

    pub fn source_order(&self) -> Signal<Vec<String>> {
        let settings = self.settings;
        Signal::derive(move || {
            settings.with(|s| {
                s.as_ref()
                    .map(|s| s.browse.source_order.clone())
                    .unwrap_or_default()
            })
        })
    }

    pub fn set_source_order(&self, order: Vec<String>) {
        self.update(move |s| s.browse.source_order = order);
    }

    /// Returns false when the pin was refused for being over the cap.
    pub fn toggle_pin(&self, source_id: &str) -> bool {
        let pinned = self.pinned_sources().get_untracked();

        if pinned.iter().any(|id| id == source_id) {
            let source_id = source_id.to_owned();
            self.update(move |s| s.sidebar.pinned_sources.retain(|id| *id != source_id));
            return true;
        }

        if pinned.len() >= MAX_PINNED_SOURCES {
            return false;
        }

        let source_id = source_id.to_owned();
        self.update(move |s| s.sidebar.pinned_sources.push(source_id));
        true
    }

    pub fn update(&self, patch: impl FnOnce(&mut Settings)) {
        self.apply(patch, Persist::Now);
    }

    fn apply(&self, patch: impl FnOnce(&mut Settings), persist: Persist) {
        let Some(mut next) = self.settings.get_untracked() else {
            return;
        };

        patch(&mut next);

        self.queue.update_value(SaveQueue::edited);
        self.settings.set(Some(next));

        // Either way the save about to be scheduled carries everything the
        // waiting one would have.
        self.pending.update_value(|pending| {
            if let Some(handle) = pending.take() {
                handle.clear();
            }
        });

        let store = *self;

        match persist {
            Persist::Now => store.save(),
            Persist::Debounced => {
                match set_timeout_with_handle(
                    move || {
                        store.pending.set_value(None);
                        store.save();
                    },
                    SAVE_DEBOUNCE,
                ) {
                    Ok(handle) => store.pending.set_value(Some(handle)),
                    Err(_) => store.save(),
                }
            }
        }
    }

    fn save(&self) {
        let store = *self;

        if store.queue.try_update_value(SaveQueue::request) != Some(true) {
            return;
        }

        spawn_local(async move {
            loop {
                let sent = store
                    .queue
                    .try_update_value(SaveQueue::begin)
                    .unwrap_or_default();
                let snapshot = store.settings.get_untracked();
                let args = json!({ "newSettings": snapshot });
                let result = ipc::call_unit("save_settings", args).await;

                let saved = result.is_ok();
                if saved {
                    store.saved.set_value(snapshot);
                }

                let settled = store
                    .queue
                    .try_update_value(|queue| queue.settle(sent, saved))
                    .unwrap_or(Settled::Idle);

                if settled == Settled::RollBack {
                    store.settings.set(store.saved.get_value());
                }
                if let Err(err) = result {
                    store.error.set(Some(err));
                }
                if settled != Settled::Again {
                    return;
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lone_save_settles() {
        let mut queue = SaveQueue::default();
        queue.edited();

        assert!(queue.request());
        let sent = queue.begin();
        assert_eq!(queue.settle(sent, true), Settled::Idle);
        assert!(queue.request());
    }

    #[test]
    fn edits_during_a_save_share_the_next_one() {
        let mut queue = SaveQueue::default();
        queue.edited();
        assert!(queue.request());
        let sent = queue.begin();

        for _ in 0..3 {
            queue.edited();
            assert!(!queue.request());
        }

        assert_eq!(queue.settle(sent, true), Settled::Again);
        let sent = queue.begin();
        assert_eq!(sent, 4);
        assert_eq!(queue.settle(sent, true), Settled::Idle);
    }

    #[test]
    fn only_the_latest_edit_is_rolled_back() {
        let mut queue = SaveQueue::default();
        queue.edited();
        assert!(queue.request());
        let sent = queue.begin();
        queue.edited();
        queue.request();

        assert_eq!(queue.settle(sent, false), Settled::Again);
        let sent = queue.begin();
        assert_eq!(queue.settle(sent, false), Settled::RollBack);
    }

    #[test]
    fn a_failure_leaves_an_edit_still_waiting_on_its_debounce() {
        let mut queue = SaveQueue::default();
        queue.edited();
        assert!(queue.request());
        let sent = queue.begin();
        queue.edited();

        assert_eq!(queue.settle(sent, false), Settled::Idle);
        assert!(queue.request());
    }
}
