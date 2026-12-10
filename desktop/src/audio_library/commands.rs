use crate::events::{emit_changed, Entity};
use crate::app_state::AppState;
use crate::error::AppResult;
use crate::audio_library::{self, AudioFilters, AudioItem, AudioStats, ExportOpts, ExportResult, IntegrityIssue, MoveResult};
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
    state.picked.consume(&opts.dest)?;
    audio_library::export_dataset(&state.db, &state.audio_dir(), opts).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn audio_move_dir(app: AppHandle, state: State<'_, AppState>, new_dir: String) -> AppResult<MoveResult> {
    let dir = state.picked.consume(&new_dir)?;
    let r = audio_library::move_dir(&state, &dir).await?;
    // F-AUD-03 : le nouveau dossier doit etre lisible par le lecteur audio du webview.
    crate::system::windows::allow_audio_dir(&app, &dir);
    emit_changed(&app, Entity::Settings);
    Ok(r)
}
