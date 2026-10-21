use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::services::backup;
use std::path::Path;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

/// F-SET-09 : sauvegarde complete (.zip) : base + parametres (sans secrets) + audio optionnel.
#[tauri::command(rename_all = "snake_case")]
pub async fn backup_create(state: State<'_, AppState>, path: String, include_audio: bool) -> AppResult<String> {
    backup::create_zip(&state, Path::new(&path), include_audio).await
}

/// Valide et prepare la restauration ; elle s'applique au prochain demarrage (le frontend relance l'appli).
#[tauri::command(rename_all = "snake_case")]
pub fn backup_restore(state: State<'_, AppState>, path: String) -> AppResult<()> {
    backup::stage_restore(&state.paths, Path::new(&path))
}

/// Ouvre un dossier dans l'Explorateur : data | logs | audio | backups.
#[tauri::command(rename_all = "snake_case")]
pub fn app_open_folder(app: AppHandle, state: State<'_, AppState>, kind: String) -> AppResult<()> {
    let dir = match kind.as_str() {
        "data" => state.paths.root.clone(),
        "logs" => state.paths.logs.clone(),
        "audio" => state.audio_dir(),
        "backups" => state.paths.backups.clone(),
        _ => return Err(AppError::invalid("unknown folder kind")),
    };
    std::fs::create_dir_all(&dir)?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| AppError::Other(e.to_string()))
}
