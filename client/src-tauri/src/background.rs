use crate::commands::library::run_refresh;
use crate::AppState;
use nomanga_services::library::RefreshScope;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

const IDLE_POLL: Duration = Duration::from_secs(30 * 60);

const EVICT_SWEEP: Duration = Duration::from_secs(60);
const EVICT_AFTER: Duration = Duration::from_secs(5 * 60);

// A loaded source holds several MB of compiled code that comes back when it is
// dropped, and rebuilding costs on the order of 10ms -- cheap enough that the
// user never sees it, so browsing one source does not keep every source they
// visited earlier resident for the rest of the session. Kept separate from the
// library refresh loop, whose interval is user-configurable and far too coarse
// to sweep on.
pub async fn evict_loop(app: AppHandle) {
    loop {
        tokio::time::sleep(EVICT_SWEEP).await;

        let registry = {
            let state = app.state::<AppState>();
            state.registry.clone()
        };

        let Ok(registry) = registry.read() else {
            continue;
        };
        let evicted = registry.evict_idle(EVICT_AFTER);
        drop(registry);

        // Dropping the sources returned their pages to the allocator, which
        // holds on to them by default -- so without this the sweep frees
        // megabytes that the OS, and every memory readout the user can see, goes
        // on counting against the app. Only worth the walk when something
        // actually went.
        if evicted > 0 {
            crate::memory::release_to_os();
        }
    }
}

// Owned values, so no settings lock guard is held across the loop's awaits.
fn read_config(app: &AppHandle) -> (Option<Duration>, bool) {
    let state = app.state::<AppState>();
    let config = match state.settings.read() {
        Ok(s) => (
            s.system.background_updates.duration(),
            s.system.enable_notifications,
        ),
        Err(_) => (None, false),
    };
    config
}

pub async fn run_loop(app: AppHandle) {
    let (bg_notify, refresh_lock) = {
        let state = app.state::<AppState>();
        (state.bg_notify.clone(), state.refresh_lock.clone())
    };

    loop {
        // Armed before the config is read, so a settings change landing
        // between the read and the wait still cuts the wait short.
        let notified = bg_notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();

        let (interval, _) = read_config(&app);
        let wait = interval.unwrap_or(IDLE_POLL);

        tokio::select! {
            _ = tokio::time::sleep(wait) => {}
            _ = &mut notified => continue,
        }

        if interval.is_none() {
            continue;
        }

        // Re-read: the user may have disabled updates during the wait.
        let (interval_now, notify) = read_config(&app);
        if interval_now.is_none() {
            continue;
        }

        // A manual refresh already running covers this tick.
        let Ok(_guard) = refresh_lock.try_lock() else {
            continue;
        };

        let (pool, registry, cancel) = {
            let state = app.state::<AppState>();
            (
                state.pool.clone(),
                state.registry.clone(),
                state.refresh_cancel.clone(),
            )
        };

        // force = false so the per-series throttle still applies. The cancel
        // flag is shared with the manual run on purpose: to the user there is
        // one "checking for updates" in progress, and Stop should end whichever
        // one is behind it.
        let summary = run_refresh(
            &pool,
            &registry,
            &app,
            RefreshScope::All,
            false,
            &cancel,
            &_guard,
        )
        .await;
        if let Ok(summary) = summary {
            if summary.new_chapters > 0 && notify {
                let body = if summary.new_chapters == 1 {
                    "1 new chapter in your library".to_string()
                } else {
                    format!("{} new chapters in your library", summary.new_chapters)
                };
                let _ = app
                    .notification()
                    .builder()
                    .title("nomanga")
                    .body(body)
                    .show();
            }
        }
    }
}
