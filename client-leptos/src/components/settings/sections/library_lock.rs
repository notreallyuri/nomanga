use leptos::prelude::*;
use nomanga_dto::settings::system::CategoryLockSession;

use crate::components::nc::button::{Button, ButtonType, ButtonVariant};
use crate::components::nc::dialog::*;
use crate::components::nc::input::{Input, InputType};
use crate::components::nc::label::Label;
use crate::components::settings::components::{SettingAction, SettingSelect};
use crate::services::debug::LibraryLock;
use crate::services::settings::SettingsStore;

const IDLE_MINUTES: [u32; 5] = [1, 5, 15, 30, 60];

const SESSIONS: [(&str, &str); 3] = [
    ("UntilAppCloses", "Until the app closes"),
    ("UntilLeave", "Until I leave the category"),
    ("IdleTimeout", "After a period of inactivity"),
];

fn minute_label(minutes: u32) -> &'static str {
    match minutes {
        1 => "1 minute",
        5 => "5 minutes",
        15 => "15 minutes",
        30 => "30 minutes",
        _ => "60 minutes",
    }
}

#[component]
pub fn LibraryLockGroup() -> impl IntoView {
    let lock = LibraryLock::expect();
    let store = SettingsStore::expect();
    lock.ensure_loaded();

    let open = RwSignal::new(false);
    let has_password = Signal::derive(move || lock.is_set.get() == Some(true));

    let session = store.bind_text(
        |settings| match settings.system.category_lock_session {
            CategoryLockSession::UntilAppCloses => "UntilAppCloses",
            CategoryLockSession::UntilLeave => "UntilLeave",
            CategoryLockSession::IdleTimeout => "IdleTimeout",
        },
        |settings, value| {
            settings.system.category_lock_session = match value {
                "UntilLeave" => CategoryLockSession::UntilLeave,
                "IdleTimeout" => CategoryLockSession::IdleTimeout,
                _ => CategoryLockSession::UntilAppCloses,
            };
        },
    );

    let idle = store.bind_text(
        |settings| minute_key(settings.system.category_lock_idle_minutes),
        |settings, value| {
            settings.system.category_lock_idle_minutes = value.parse().unwrap_or(15);
        },
    );

    let timed_out = Signal::derive(move || session.get().as_deref() == Some("IdleTimeout"));

    view! {
        <SettingAction
            label="Library password"
            description=Signal::derive(move || {
                if has_password.get() {
                    "Categories marked as locked ask for this before they open."
                } else {
                    "Set one to make a category lockable, from its options in Manage categories."
                }
            })
            action_label=Signal::derive(move || {
                if has_password.get() { "Change password" } else { "Set password" }
            })
            on_action=Callback::new(move |_| open.set(true))
        />

        <SettingSelect
            label="Keep unlocked"
            description="How long a category stays open once you have unlocked it"
            value=session
            options=SESSIONS.to_vec()
        />

        <Show when=move || timed_out.get()>
            <SettingSelect
                label="Inactivity timeout"
                description="Locked categories close again after this much inactivity"
                value=idle
                options=idle_options()
            />
        </Show>

        <PasswordDialog open=open has_password=has_password />
    }
}

fn idle_options() -> Vec<(&'static str, &'static str)> {
    IDLE_MINUTES
        .iter()
        .map(|minutes| (minute_key(*minutes), minute_label(*minutes)))
        .collect()
}

fn minute_key(minutes: u32) -> &'static str {
    match minutes {
        1 => "1",
        5 => "5",
        30 => "30",
        60 => "60",
        _ => "15",
    }
}

/// Lives inside the portal, which mounts it fresh on every open -- so the
/// fields start empty each time rather than holding what was typed and
/// abandoned last time.
#[component]
fn PasswordDialog(open: RwSignal<bool>, #[prop(into)] has_password: Signal<bool>) -> impl IntoView {
    view! {
        <Dialog open=open>
            <DialogPortal>
                {move || view! { <Body open=open has_password=has_password.get() /> }}
            </DialogPortal>
        </Dialog>
    }
}

#[component]
fn Body(open: RwSignal<bool>, has_password: bool) -> impl IntoView {
    let lock = LibraryLock::expect();

    let current = RwSignal::new(String::new());
    let next = RwSignal::new(String::new());
    let confirm = RwSignal::new(String::new());

    let mismatch = Signal::derive(move || !confirm.get().is_empty() && next.get() != confirm.get());
    let can_save = Signal::derive(move || {
        !next.get().is_empty()
            && next.get() == confirm.get()
            && (!has_password || !current.get().is_empty())
    });

    let submit = move || {
        if !can_save.get_untracked() {
            return;
        }

        lock.set_password(
            has_password.then(|| current.get_untracked()),
            next.get_untracked(),
        );
        open.set(false);
    };

    view! {
        <DialogHeader>
            <DialogTitle>
                {if has_password { "Change library password" } else { "Set library password" }}
            </DialogTitle>
            <DialogDescription>
                "This gates locked categories inside the app. It is not encryption — the entries stay readable in the database, in backups, and in sync snapshots. If you forget it, Settings → Developer can reset the lock, which unlocks every locked category."
            </DialogDescription>
        </DialogHeader>

        <form
            class="flex flex-col gap-3"
            on:submit=move |ev: leptos::ev::SubmitEvent| {
                ev.prevent_default();
                submit();
            }
        >
            <Show when=move || has_password>
                <div class="flex flex-col gap-1.5">
                    <Label>"Current password"</Label>
                    <Input input_type=InputType::Password model=current />
                </div>
            </Show>

            <div class="flex flex-col gap-1.5">
                <Label>"New password"</Label>
                <Input input_type=InputType::Password model=next />
            </div>

            <div class="flex flex-col gap-1.5">
                <Label>"Confirm password"</Label>
                <Input
                    input_type=InputType::Password
                    model=confirm
                    attr:aria-invalid=move || mismatch.get().then_some("true")
                />
                <Show when=move || mismatch.get()>
                    <p class="text-destructive text-xs">"The passwords do not match."</p>
                </Show>
            </div>

            <DialogFooter>
                <Button
                    r#type=ButtonType::Button
                    variant=ButtonVariant::Ghost
                    on_click=Callback::new(move |_| open.set(false))
                >
                    "Cancel"
                </Button>
                <Button
                    r#type=ButtonType::Submit
                    disabled=Signal::derive(move || !can_save.get() || lock.busy.get())
                >
                    {move || if lock.busy.get() { "Saving\u{2026}" } else { "Save" }}
                </Button>
            </DialogFooter>
        </form>
    }
}
