use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_core::extension::source::SourceInfo;
use nomanga_dto::challenge::ChallengeOutcome;
use phosphor_leptos::{CIRCLE_NOTCH, Icon, SHIELD_CHECK};
use serde_json::json;

use crate::components::nc::button::{Button, ButtonVariant};
use crate::components::nc::dialog::*;
use crate::components::nc::toast::{ToastContext, ToastVariant, use_toast};
use crate::services::ipc;

/// Long enough to read a list of cookie names off before it goes.
const DIAGNOSTIC_TOAST_MS: f64 = 30_000.0;

/// Opens the source's browser check in its own window while `open` holds, and
/// waits there for the clearance. Closing the dialog -- or the screen that owns
/// it -- closes the window, which is what lets the pending solve resolve now
/// rather than at its timeout.
#[component]
pub fn ChallengeDialog(
    #[prop(into)] source: Signal<Option<SourceInfo>>,
    open: RwSignal<bool>,
    #[prop(optional, into)] on_solved: Option<Callback<()>>,
) -> impl IntoView {
    let toast = use_toast();

    // Every solve and every cancel takes a new id; an answer is only acted on
    // while its id is still the current one.
    let run_id = StoredValue::new(0u64);
    let in_flight = StoredValue::new(false);

    let cancel = move || {
        if !in_flight.try_get_value().unwrap_or(false) {
            return;
        }

        run_id.try_update_value(|id| *id += 1);
        in_flight.try_set_value(false);

        spawn_local(async move {
            let _ = ipc::call_unit("cancel_challenge", json!({})).await;
        });
    };

    Effect::new(move |_| {
        if !open.get() {
            cancel();
            return;
        }

        let Some(source_id) = source.with(|source| {
            source
                .as_ref()
                .filter(|info| info.challenge.is_some())
                .map(|info| info.id.clone())
        }) else {
            return;
        };

        if in_flight.get_value() {
            return;
        }

        let run = run_id.try_update_value(|id| {
            *id += 1;
            *id
        });
        in_flight.set_value(true);

        spawn_local(async move {
            let args = json!({ "sourceId": source_id });
            let result = ipc::call::<ChallengeOutcome>("solve_challenge", args).await;

            if run_id.try_get_value() != run {
                return;
            }

            report(toast, result, on_solved);

            in_flight.try_set_value(false);
            open.try_set(false);
        });
    });

    on_cleanup(cancel);

    let source_name = move || {
        source.with(|source| {
            source
                .as_ref()
                .map(|info| info.name.clone())
                .unwrap_or_else(|| "This source".to_owned())
        })
    };

    view! {
        <Dialog open=open>
            <DialogPortal show_close=false>
                <DialogHeader>
                    <DialogTitle class="flex items-center gap-2">
                        <Icon icon=SHIELD_CHECK size="18px" />
                        "Verify you are human"
                    </DialogTitle>
                    <DialogDescription>
                        {source_name}
                        " is behind a browser check. Complete it in the window that just opened — nomanga keeps the clearance for the rest of the session."
                    </DialogDescription>
                </DialogHeader>

                <div class="flex items-center gap-2 py-2 text-muted-foreground text-xs">
                    <span class="animate-spin">
                        <Icon icon=CIRCLE_NOTCH size="14px" />
                    </span>
                    "Waiting for the check to pass…"
                </div>

                <DialogFooter>
                    <Button
                        variant=ButtonVariant::Ghost
                        on_click=Callback::new(move |_| open.set(false))
                    >
                        "Cancel"
                    </Button>
                </DialogFooter>
            </DialogPortal>
        </Dialog>
    }
}

fn report(
    toast: ToastContext,
    result: Result<ChallengeOutcome, String>,
    on_solved: Option<Callback<()>>,
) {
    let outcome = match result {
        Ok(outcome) => outcome,
        Err(err) => {
            toast.toast(err).variant(ToastVariant::Destructive).show();
            return;
        }
    };

    if outcome.solved {
        toast.toast("Challenge cleared").show();
        if let Some(on_solved) = on_solved {
            on_solved.try_run(());
        }
        return;
    }

    if let Some(err) = outcome.error.as_ref().filter(|_| outcome.reads == 0) {
        // The store never answered, so nothing can be concluded about whether
        // the site issued a clearance.
        toast
            .toast(format!("Could not read the window's cookies: {err}"))
            .variant(ToastVariant::Destructive)
            .show();
        return;
    }

    if outcome.reads > 0 {
        let message = if outcome.seen.is_empty() {
            format!(
                "No cookies at all at {} after {} reads.",
                outcome.landed, outcome.reads
            )
        } else {
            format!(
                "No clearance found at {}. Cookies present: {}",
                outcome.landed,
                outcome.seen.join(", ")
            )
        };

        toast.toast(message).duration(DIAGNOSTIC_TOAST_MS).show();
        return;
    }

    toast.toast("Challenge was not completed").show();
}
