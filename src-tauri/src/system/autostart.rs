//! Synchronise le parametre `app.autostart` avec le plugin (F-CORE-01).
use crate::app_state::AppState;
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;
use tokio::sync::broadcast::error::RecvError;

fn apply(app: &AppHandle, enabled: bool) {
    // En dev, on n'ecrit pas l'executable de debug dans le registre Windows.
    if cfg!(debug_assertions) {
        return;
    }
    let launcher = app.autolaunch();
    let current = launcher.is_enabled().unwrap_or(false);
    let res = match (enabled, current) {
        (true, false) => launcher.enable(),
        (false, true) => launcher.disable(),
        _ => Ok(()),
    };
    if let Err(e) = res {
        tracing::warn!("autostart sync failed: {e}");
    }
}

/// Applique la valeur courante puis suit les changements.
pub fn spawn_sync(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let mut rx = state.settings.subscribe();
        apply(&app, state.settings.get("app.autostart"));
        loop {
            match rx.recv().await {
                Ok(c) if c.key == "app.autostart" => apply(&app, c.value.as_bool().unwrap_or(true)),
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => break,
            }
        }
    });
}
