use leptos::prelude::*;
use nocomponents::utils::types::Align;
use nomanga_dto::sync::SyncStatus;

use crate::components::nc::alert_dialog::*;
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::dropdown_menu::*;
use crate::components::nc::input::Input;
use crate::components::nc::label::Label;
use crate::components::settings::components::{SettingAction, SettingRow};
use crate::services::backup::restart_app;
use crate::services::dates;
use crate::services::sync::Sync;
use crate::services::toast;

struct Preset {
    name: &'static str,
    hint: &'static str,
    push: &'static str,
    pull: &'static str,
}

const PRESETS: [Preset; 4] = [
    Preset {
        name: "Proton Drive",
        hint: "Run `proton-drive auth login` on each device first \u{2014} the command runs non-interactively and cannot answer a prompt.",
        push: "proton-drive filesystem upload -c replace -t {folder} /my-files",
        pull: "proton-drive filesystem download -c replace /my-files/{folder_name} {folder_parent}",
    },
    Preset {
        name: "rclone",
        hint: "Replace `remote:` with the remote you configured in `rclone config`. Works with Drive, Dropbox, OneDrive, S3 and Proton Drive.",
        push: "rclone sync {folder} remote:nomanga-sync",
        pull: "rclone sync remote:nomanga-sync {folder}",
    },
    Preset {
        name: "rsync over SSH",
        hint: "Replace `user@host`, and set up key-based login so it never prompts. The trailing slashes matter: they mean \u{201c}the contents of\u{201d}.",
        push: "rsync -az --delete {folder}/ user@host:nomanga-sync/",
        pull: "rsync -az --delete user@host:nomanga-sync/ {folder}/",
    },
    Preset {
        name: "Desktop sync client",
        hint: "Dropbox, OneDrive, Syncthing or the Proton Drive desktop app need no commands at all \u{2014} point the sync folder above at the synced directory instead.",
        push: "",
        pull: "",
    },
];

#[component]
pub fn SyncGroup() -> impl IntoView {
    let sync = Sync::load();

    toast::announce(sync.error);
    toast::drain(sync.notice);

    let confirming = RwSignal::new(false);

    view! {
        {move || {
            let Some(status) = sync.status.get() else {
                return ().into_any();
            };

            view! { <Body sync=sync status=status confirming=confirming /> }.into_any()
        }}

        <AlertDialog open=sync.pulled>
            <AlertDialogPortal>
                <AlertDialogHeader>
                    <AlertDialogTitle>"Snapshot applied"</AlertDialogTitle>
                    <AlertDialogDescription>
                        "Restart to finish applying the restored settings."
                    </AlertDialogDescription>
                </AlertDialogHeader>
                <AlertDialogFooter>
                    <AlertDialogCancel>"Later"</AlertDialogCancel>
                    <AlertDialogAction on_click=Callback::new(move |_| restart_app())>
                        "Restart now"
                    </AlertDialogAction>
                </AlertDialogFooter>
            </AlertDialogPortal>
        </AlertDialog>
    }
}

#[component]
fn Body(sync: Sync, status: SyncStatus, confirming: RwSignal<bool>) -> impl IntoView {
    let configured = status.folder.is_some();
    let hooked = status.post_push_command.is_some() || status.pre_pull_command.is_some();
    let stale = status.local_changes_since_remote;
    let has_remote = status.remote_created_at.is_some();

    let remote = match (&status.remote_created_at, &status.remote_device_name) {
        (Some(at), Some(name)) => format!("{name} \u{b7} {}", dates::relative(at)),
        (Some(at), None) => dates::relative(at),
        _ => "No snapshot yet".to_owned(),
    };

    let folder_description = if hooked {
        format!(
            "Staging only \u{2014} your commands carry snapshots to and from the remote. {}",
            status.folder.clone().unwrap_or_default()
        )
    } else {
        status.folder.clone().unwrap_or_else(|| {
            "Point this at a shared or cloud-synced folder your other device can read.".to_owned()
        })
    };

    let snapshot_description = if !configured {
        format!(
            "Push writes a snapshot to the folder, Pull reads it back. This device is \u{201c}{}\u{201d}.",
            status.device_name
        )
    } else if status.remote_is_this_device {
        format!("{remote} (this device)")
    } else {
        remote
    };

    view! {
        <SettingRow label="Sync folder" description=folder_description>
            <Button
                size=ButtonSize::Sm
                variant=ButtonVariant::Outline
                on_click=Callback::new(move |_| sync.pick_folder())
            >
                {if configured { "Change" } else { "Choose folder" }}
            </Button>
        </SettingRow>

        <SettingRow label="Latest snapshot" description=snapshot_description>
            <div class="flex gap-2">
                <Button
                    size=ButtonSize::Sm
                    variant=ButtonVariant::Outline
                    disabled=Signal::derive(move || !configured || sync.pushing.get())
                    on_click=Callback::new(move |_| sync.push())
                >
                    {move || if sync.pushing.get() { "Pushing\u{2026}" } else { "Push" }}
                </Button>

                <Button
                    size=ButtonSize::Sm
                    variant=ButtonVariant::Outline
                    disabled=Signal::derive(move || {
                        !configured || sync.pulling.get() || !has_remote
                    })
                    on_click=Callback::new(move |_| confirming.set(true))
                >
                    {move || if sync.pulling.get() { "Pulling\u{2026}" } else { "Pull" }}
                </Button>
            </div>
        </SettingRow>

        <HookFields
            sync=sync
            post_push=status.post_push_command.clone()
            pre_pull=status.pre_pull_command.clone()
        />

        <Show when=move || stale>
            <p class="pb-4 text-destructive text-xs">
                "This device has activity newer than that snapshot. Pulling replaces your library with the snapshot and discards it — push first if you want to keep it."
            </p>
        </Show>

        <AlertDialog open=confirming>
            <AlertDialogPortal>
                <AlertDialogHeader>
                    <AlertDialogTitle>"Replace this device's library?"</AlertDialogTitle>
                    <AlertDialogDescription>
                        {format!(
                            "Pulling makes this device match the snapshot exactly. Your current library, categories and reading history are deleted first.{}",
                            if stale {
                                " This device has changes newer than the snapshot, and they will be lost."
                            } else {
                                ""
                            },
                        )}
                    </AlertDialogDescription>
                </AlertDialogHeader>
                <AlertDialogFooter>
                    <AlertDialogCancel />
                    <AlertDialogAction on_click=Callback::new(move |_| {
                        confirming.set(false);
                        sync.pull();
                    })>"Pull and replace"</AlertDialogAction>
                </AlertDialogFooter>
            </AlertDialogPortal>
        </AlertDialog>
    }
}

#[component]
fn HookFields(sync: Sync, post_push: Option<String>, pre_pull: Option<String>) -> impl IntoView {
    let open = RwSignal::new(post_push.is_some() || pre_pull.is_some());
    let push = RwSignal::new(post_push.unwrap_or_default());
    let pull = RwSignal::new(pre_pull.unwrap_or_default());
    let hint = RwSignal::new(None::<&'static str>);

    let save = move |_| {
        let blank = |value: String| (!value.trim().is_empty()).then_some(value);
        sync.set_hooks(blank(push.get_untracked()), blank(pull.get_untracked()));
    };

    view! {
        <Show
            when=move || open.get()
            fallback=move || {
                view! {
                    <SettingAction
                        label="Upload / download commands"
                        description="Run a command after Push and before Pull, to carry the folder to a remote the filesystem cannot reach — Proton Drive, rclone, rsync."
                        action_label="Set up"
                        on_action=Callback::new(move |_| open.set(true))
                    />
                }
            }
        >
            <div class="space-y-3 py-4">
                <div>
                    <Label class="font-medium text-sm">"Upload / download commands"</Label>
                    <p class="mt-0.5 text-muted-foreground text-xs">
                        <code>"{folder}"</code>
                        " becomes the sync folder path, and "
                        <code>"{folder_name}"</code>
                        " / "
                        <code>"{folder_parent}"</code>
                        " its name and containing directory. Push fails if the upload fails, and Pull stops before touching your library if the download fails."
                    </p>
                </div>

                <div class="space-y-1">
                    <Label class="text-xs" attr:r#for="sync-post-push">"After Push (upload)"</Label>
                    <Input
                        id="sync-post-push"
                        model=push
                        attr:placeholder=PRESETS[0].push
                    />
                </div>

                <div class="space-y-1">
                    <Label class="text-xs" attr:r#for="sync-pre-pull">"Before Pull (download)"</Label>
                    <Input id="sync-pre-pull" model=pull attr:placeholder=PRESETS[0].pull />
                </div>

                <Show when=move || hint.get().is_some()>
                    <p class="text-muted-foreground text-xs">{move || hint.get()}</p>
                </Show>

                <div class="flex gap-2">
                    <Button
                        size=ButtonSize::Sm
                        disabled=sync.saving_hooks
                        on_click=Callback::new(save)
                    >
                        "Save"
                    </Button>

                    <DropdownMenu>
                        <DropdownMenuTrigger size=ButtonSize::Sm variant=ButtonVariant::Outline>
                            "Insert example"
                        </DropdownMenuTrigger>
                        <DropdownMenuPortal>
                            <DropdownMenuContent align=Align::End>
                                {PRESETS
                                    .iter()
                                    .map(|preset| {
                                        view! {
                                            <DropdownMenuItem on_click=Callback::new(move |_| {
                                                push.set(preset.push.to_owned());
                                                pull.set(preset.pull.to_owned());
                                                hint.set(Some(preset.hint));
                                            })>{preset.name}</DropdownMenuItem>
                                        }
                                    })
                                    .collect_view()}
                            </DropdownMenuContent>
                        </DropdownMenuPortal>
                    </DropdownMenu>
                </div>
            </div>
        </Show>
    }
}
