use leptos::prelude::*;

use crate::components::settings::SettingsTabs;

#[derive(Clone, Copy)]
pub struct UISettingsContext {
    pub open: RwSignal<bool>,
    pub active: RwSignal<SettingsTabs>,
    pub source_target: RwSignal<Option<String>>,
}

impl UISettingsContext {
    pub fn provide() -> Self {
        let ctx = Self {
            open: RwSignal::new(false),
            active: RwSignal::new(SettingsTabs::default()),
            source_target: RwSignal::new(None),
        };

        Effect::new(move |_| {
            if !ctx.open.get() {
                ctx.source_target.set(None);
            }
        });

        provide_context(ctx);
        ctx
    }

    pub fn expect() -> Self {
        expect_context::<Self>()
    }

    pub fn set_active(&self, tab: SettingsTabs) {
        self.source_target.set(None);
        self.active.set(tab);
    }

    pub fn open_at(&self, tab: SettingsTabs) {
        self.active.set(tab);
        self.source_target.set(None);
        self.open.set(true);
    }

    pub fn open_source(&self, source_id: impl Into<String>) {
        self.active.set(SettingsTabs::Sources);
        self.source_target.set(Some(source_id.into()));
        self.open.set(true);
    }

    pub fn close(&self) {
        self.open.set(false);
    }
}
