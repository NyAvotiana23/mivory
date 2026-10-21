use super::emit_changed;
use crate::app_state::AppState;
use crate::error::AppResult;
use crate::services::audio_library::{self, AudioFilters, AudioItem, AudioStats, ExportOpts, ExportResult, IntegrityIssue, MoveResult};
use std::path::Path;
use tauri::{AppHandle, State};

#[tauri::command(rename_all = "snake_case")]
pub async fn audio_library_list(state: State<'_, AppState>, filters: Option<AudioFilters>) -> AppResult<Vec<AudioItem>> {
    audio_library::list(&state.db, &filters.unwrap_or_default()).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn audio_library_stats(state: State<'_, AppState>) -> AppResult<AudioStats> {
    audio_library::stats(&state.db, &state.audio_dir()).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn audio_integrity_check(state: State<'_, AppState>) -> AppResult<Vec<IntegrityIssue>> {
    audio_library::integrity_check(&state.db, &state.audio_dir()).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn audio_export_dataset(state: State<'_, AppState>, opts: ExportOpts) -> AppResult<ExportResult> {
    audio_library::export_dataset(&state.db, &state.audio_dir(), opts).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn audio_move_dir(app: AppHandle, state: State<'_, AppState>, new_dir: String) -> AppResult<MoveResult> {
    let r = audio_library::move_dir(&state, Path::new(&new_dir)).await?;
    emit_changed(&app, "settings");
    Ok(r)
}
