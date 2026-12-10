use crate::events::{emit_changed, Entity};
use crate::app_state::AppState;
use crate::error::AppResult;
use crate::kanban::{self, KanbanColumn};
use tauri::{AppHandle, State};

#[tauri::command(rename_all = "snake_case")]
pub async fn kanban_list_columns(state: State<'_, AppState>, project_id: String) -> AppResult<Vec<KanbanColumn>> {
    kanban::list_columns(&state.db, &project_id).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn kanban_create_column(app: AppHandle, state: State<'_, AppState>, project_id: String, name: String, status_key: String) -> AppResult<KanbanColumn> {
    let c = kanban::create_column(&state.db, &project_id, &name, &status_key).await?;
    emit_changed(&app, Entity::Kanban);
    Ok(c)
}

/// `name` null/vide = libelle par defaut.
#[tauri::command(rename_all = "snake_case")]
pub async fn kanban_rename_column(app: AppHandle, state: State<'_, AppState>, id: String, name: Option<String>) -> AppResult<KanbanColumn> {
    let c = kanban::rename_column(&state.db, &id, name.as_deref()).await?;
    emit_changed(&app, Entity::Kanban);
    Ok(c)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn kanban_reorder_columns(app: AppHandle, state: State<'_, AppState>, project_id: String, ordered_ids: Vec<String>) -> AppResult<Vec<KanbanColumn>> {
    let c = kanban::reorder_columns(&state.db, &project_id, &ordered_ids).await?;
    emit_changed(&app, Entity::Kanban);
    Ok(c)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn kanban_set_column_hidden(app: AppHandle, state: State<'_, AppState>, id: String, hidden: bool) -> AppResult<KanbanColumn> {
    let c = kanban::set_hidden(&state.db, &id, hidden).await?;
    emit_changed(&app, Entity::Kanban);
    Ok(c)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn kanban_delete_column(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    kanban::delete_column(&state.db, &id).await?;
    emit_changed(&app, Entity::Kanban);
    emit_changed(&app, Entity::Tasks);
    Ok(())
}
