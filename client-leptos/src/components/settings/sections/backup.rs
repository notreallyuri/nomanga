use leptos::prelude::*;
use nomanga_dto::backup::ImportMode;

use crate::components::nc::alert_dialog::*;
use crate::components::settings::components::SettingAction;
use crate::services::backup::{Backup, restart_app};
use crate::services::toast;

#[component]
pub fn BackupGroup() -> impl IntoView {
    let backup = Backup::new();

    // Built here rather than in `Bridge`, so it reports into the toast channel
    // itself instead of through the watcher that only knows the global stores.
    toast::announce(backup.error);
    toast::drain(backup.notice);

    let choosing = RwSignal::new(false);
    let reporting = RwSignal::new(false);

    // The two dialogs are driven by what the flow is holding, and dismissing
    // one has to drop that too or it would reopen on the next render.
    Effect::new(move |_| choosing.set(backup.pending.get().is_some()));
    Effect::new(move |_| {
        if !choosing.get() && backup.pending.with_untracked(Option::is_some) {
            backup.pending.set(None);
        }
    });

    Effect::new(move |_| reporting.set(backup.report.get().is_some()));
    Effect::new(move |_| {
        if !reporting.get() && backup.report.with_untracked(Option::is_some) {
            backup.report.set(None);
        }
    });

    view! {
        <SettingAction
            label="Export backup"
            description="Library, categories, reading history, and settings. Downloads and cached covers are not included."
            action_label=Signal::derive(move || {
                if backup.exporting.get() { "Saving\u{2026}" } else { "Export" }
            })
            disabled=backup.exporting
            on_action=Callback::new(move |_| backup.export())
        />

        <SettingAction
            label="Restore backup"
            description="Read a backup file back into this device."
            action_label=Signal::derive(move || {
                if backup.importing.get() { "Restoring\u{2026}" } else { "Restore" }
            })
            disabled=backup.importing
            on_action=Callback::new(move |_| backup.pick())
        />

        <AlertDialog open=choosing>
            <AlertDialogPortal>
                <AlertDialogHeader>
                    <AlertDialogTitle>"How should this backup be applied?"</AlertDialogTitle>
                    <AlertDialogDescription>
                        "Merge adds what is missing and keeps whichever reading progress is further along. Replace deletes your current library, categories and history first, leaving exactly what the backup contains."
                    </AlertDialogDescription>
                </AlertDialogHeader>
                <AlertDialogFooter>
                    <AlertDialogCancel />
                    <AlertDialogAction
                        class="bg-destructive text-destructive-foreground hover:bg-destructive/90"
                        on_click=Callback::new(move |_| backup.import(ImportMode::Replace))
                    >
                        "Replace everything"
                    </AlertDialogAction>
                    <AlertDialogAction on_click=Callback::new(move |_| {
                        backup.import(ImportMode::Merge)
                    })>"Merge"</AlertDialogAction>
                </AlertDialogFooter>
            </AlertDialogPortal>
        </AlertDialog>

        <AlertDialog open=reporting>
            <AlertDialogPortal>
                <AlertDialogHeader>
                    <AlertDialogTitle>"Backup restored"</AlertDialogTitle>
                    <AlertDialogDescription>
                        {move || {
                            let report = backup.report.get().unwrap_or_default();
                            format!(
                                "{} series, {} new categories, {} read chapters and {} progress records were applied. Restart to finish applying the restored settings.",
                                report.entries,
                                report.categories,
                                report.read_chapters,
                                report.progress,
                            )
                        }}
                    </AlertDialogDescription>

                    {move || {
                        let missing = backup
                            .report
                            .get()
                            .map(|report| report.missing_extensions)
                            .unwrap_or_default();

                        (!missing.is_empty())
                            .then(|| {
                                let ids = missing
                                    .into_iter()
                                    .map(|extension| extension.id)
                                    .collect::<Vec<_>>()
                                    .join(", ");

                                view! {
                                    <p class="text-destructive text-sm">
                                        {format!(
                                            "Not installed here: {ids}. Those series will not load until you install them.",
                                        )}
                                    </p>
                                }
                            })
                    }}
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
