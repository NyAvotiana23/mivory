use crate::events::{emit_changed, Entity};
use crate::app_state::AppState;
use crate::error::AppResult;
use crate::notes::{self, EmptyTrashResult, Note, NoteDetail, NoteFilters, NoteSummary, NoteVersion};
use tauri::{AppHandle, State};

#[tauri::command(rename_all = "snake_case")]
pub async fn notes_list(state: State<'_, AppState>, filters: Option<NoteFilters>) -> AppResult<Vec<NoteSummary>> {
    notes::list(&state.db, &filters.unwrap_or_default()).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn notes_get(state: State<'_, AppState>, id: String) -> AppResult<NoteDetail> {
    notes::get(&state.db, &id).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn notes_create_text(app: AppHandle, state: State<'_, AppState>, project_id: String, content: String) -> AppResult<Note> {
    let n = notes::create_text(&state.db, &project_id, &content).await?;
    state.job_notify.notify_one();
    emit_changed(&app, Entity::Notes);
    Ok(n)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn notes_update_content(app: AppHandle, state: State<'_, AppState>, id: String, content: String) -> AppResult<Note> {
    let n = notes::update_content(&state.db, &id, &content).await?;
    emit_changed(&app, Entity::Notes);
    Ok(n)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn notes_list_versions(state: State<'_, AppState>, id: String) -> AppResult<Vec<NoteVersion>> {
    notes::list_versions(&state.db, &id).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn notes_restore_version(app: AppHandle, state: State<'_, AppState>, id: String, version_id: i64) -> AppResult<Note> {
    let n = notes::restore_version(&state.db, &id, version_id).await?;
    emit_changed(&app, Entity::Notes);
    Ok(n)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn notes_move(app: AppHandle, state: State<'_, AppState>, id: String, project_id: String) -> AppResult<Note> {
    let n = notes::move_to_project(&state.db, &id, &project_id).await?;
    emit_changed(&app, Entity::Notes);
    emit_changed(&app, Entity::Tasks);
    emit_changed(&app, Entity::Projects);
    Ok(n)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn notes_archive(app: AppHandle, state: State<'_, AppState>, id: String, archived: bool) -> AppResult<Note> {
    let n = notes::set_archived(&state.db, &id, archived).await?;
    emit_changed(&app, Entity::Notes);
    emit_changed(&app, Entity::Projects);
    Ok(n)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn notes_trash(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    notes::trash(&state.db, &id).await?;
    emit_changed(&app, Entity::Notes);
    emit_changed(&app, Entity::Projects);
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn notes_restore(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<Note> {
    let n = notes::restore(&state.db, &id).await?;
    emit_changed(&app, Entity::Notes);
    emit_changed(&app, Entity::Projects);
    Ok(n)
}

/// Vidage explicite de la corbeille : supprime audio + lignes (L-06). Jamais automatique.
#[tauri::command(rename_all = "snake_case")]
pub async fn notes_empty_trash(app: AppHandle, state: State<'_, AppState>) -> AppResult<EmptyTrashResult> {
    let r = notes::empty_trash(&state.db).await?;
    for e in [Entity::Notes, Entity::Tasks, Entity::Projects] {
        emit_changed(&app, e);
    }
    Ok(r)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn notes_set_verified(app: AppHandle, state: State<'_, AppState>, id: String, verified: bool) -> AppResult<Note> {
    let n = notes::set_verified(&state.db, &id, verified).await?;
    emit_changed(&app, Entity::Notes);
    Ok(n)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn notes_set_language(app: AppHandle, state: State<'_, AppState>, id: String, language: String) -> AppResult<Note> {
    let n = notes::set_language(&state.db, &id, &language).await?;
    emit_changed(&app, Entity::Notes);
    Ok(n)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn notes_search(state: State<'_, AppState>, query: String, project_id: Option<String>, limit: Option<i64>) -> AppResult<Vec<NoteSummary>> {
    notes::search(&state.db, &query, project_id.as_deref(), limit).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn notes_export_markdown(state: State<'_, AppState>, note_id: Option<String>, project_id: Option<String>, dest: String) -> AppResult<String> {
    notes::export_markdown(&state.db, note_id.as_deref(), project_id.as_deref(), &state.picked.consume(&dest)?.to_string_lossy()).await
}
