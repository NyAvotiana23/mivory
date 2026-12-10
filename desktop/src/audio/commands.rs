//! Capture : enregistrement, micros, raccourcis, widget.
use crate::events::{emit_changed, Entity};
use crate::app_state::AppState;
use crate::audio::devices::{self, InputDevice};
use crate::audio::recorder::{self, RecState};
use crate::error::{AppError, AppResult};
use crate::system::{hotkeys, windows};
use serde_json::json;
use tauri::{AppHandle, State};

#[tauri::command(rename_all = "snake_case")]
pub async fn capture_toggle(app: AppHandle) -> AppResult<()> {
    recorder::toggle(&app).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn capture_start(app: AppHandle) -> AppResult<()> {
    recorder::start(&app).await
}

/// Retourne l'id de la note enregistree.
#[tauri::command(rename_all = "snake_case")]
pub async fn capture_stop(app: AppHandle) -> AppResult<Option<String>> {
    recorder::stop(&app).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn capture_cancel(app: AppHandle) -> AppResult<()> {
    recorder::cancel(&app).await
}

#[tauri::command(rename_all = "snake_case")]
pub fn capture_state(app: AppHandle) -> RecState {
    recorder::current_state(&app)
}

/// Change le projet de destination de l'enregistrement en cours.
#[tauri::command(rename_all = "snake_case")]
pub async fn capture_set_project(app: AppHandle, project_id: String) -> AppResult<()> {
    recorder::set_project(&app, &project_id).await
}

#[tauri::command(rename_all = "snake_case")]
pub fn audio_list_devices() -> Vec<InputDevice> {
    devices::list()
}

/// Ecoute le micro choisi et emet `audio://level` {level 0..1} jusqu'a `audio_level_test_stop`.
#[tauri::command(rename_all = "snake_case")]
pub fn audio_level_test_start(app: AppHandle) -> AppResult<()> {
    recorder::level_test_start(&app)
}

#[tauri::command(rename_all = "snake_case")]
pub fn audio_level_test_stop(app: AppHandle) {
    recorder::level_test_stop(&app)
}

/// Valide un raccourci (format, reserve, doublon, deja pris ailleurs). Retourne la forme normalisee.
/// `key` = parametre en cours de modification (ex. `hotkey.voice_toggle`).
#[tauri::command(rename_all = "snake_case")]
pub fn hotkeys_validate(app: AppHandle, combo: String, key: Option<String>) -> AppResult<String> {
    hotkeys::check(&app, &combo, key.as_deref()).map_err(AppError::Other)
}

/// `persist` : memorise le choix de l'utilisateur (`widget.expanded`) ; sinon redimensionnement temporaire.
#[tauri::command(rename_all = "snake_case")]
pub async fn widget_set_expanded(app: AppHandle, state: State<'_, AppState>, expanded: bool, persist: bool) -> AppResult<()> {
    windows::widget_set_expanded(&app, expanded);
    if persist {
        state.settings.set("widget.expanded", json!(expanded)).await?;
        emit_changed(&app, Entity::Settings);
    }
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn widget_reset_position(app: AppHandle) -> AppResult<()> {
    windows::widget_reset_position(&app).await;
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn widget_save_position(app: AppHandle) -> AppResult<()> {
    windows::widget_save_position(&app).await;
    Ok(())
}

/// Masque le widget (menu contextuel) et memorise `widget.visible = false`.
#[tauri::command(rename_all = "snake_case")]
pub fn widget_hide(app: AppHandle) {
    if let Some(w) = tauri::Manager::get_webview_window(&app, "widget") {
        if w.is_visible().unwrap_or(false) {
            windows::toggle_widget(&app);
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
pub fn window_open_main(app: AppHandle, route: Option<String>) {
    windows::open_main(&app, route.as_deref());
}

#[tauri::command(rename_all = "snake_case")]
pub fn window_open_quick_note(app: AppHandle) {
    windows::open_quick_note(&app);
}

/// Apres la creation d'une note texte rapide : toast dans l'app + notification Windows.
#[tauri::command(rename_all = "snake_case")]
pub async fn capture_notify_saved(app: AppHandle, project_id: String, note_id: String) -> AppResult<()> {
    recorder::notify_saved(&app, &project_id, &note_id).await;
    Ok(())
}
