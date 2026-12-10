use crate::events::{emit_changed, Entity};
use crate::app_state::AppState;
use crate::error::AppResult;
use crate::projects::{self, DeleteMode, NewProject, Project, ProjectPatch};
use tauri::{AppHandle, State};

#[tauri::command(rename_all = "snake_case")]
pub async fn projects_list(state: State<'_, AppState>, include_archived: Option<bool>) -> AppResult<Vec<Project>> {
    projects::list(&state.db, include_archived.unwrap_or(false)).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn projects_get(state: State<'_, AppState>, id: String) -> AppResult<Project> {
    projects::get(&state.db, &id).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn projects_get_default(state: State<'_, AppState>) -> AppResult<Project> {
    projects::get_default(&state.db).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn projects_create(app: AppHandle, state: State<'_, AppState>, input: NewProject) -> AppResult<Project> {
    let p = projects::create(&state.db, input).await?;
    emit_changed(&app, Entity::Projects);
    emit_changed(&app, Entity::Kanban);
    Ok(p)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn projects_update(app: AppHandle, state: State<'_, AppState>, id: String, patch: ProjectPatch) -> AppResult<Project> {
    let p = projects::update(&state.db, &id, patch).await?;
    emit_changed(&app, Entity::Projects);
    Ok(p)
}

/// Si le projet selectionne dans le widget disparait, retour au projet par defaut (F-CAP-05).
async fn reset_widget_selection(app: &AppHandle, state: &AppState, id: &str) -> AppResult<()> {
    let sel: String = state.settings.get("widget.selected_project_id");
    if sel == id {
        state.settings.reset("widget.selected_project_id").await?;
        emit_changed(app, Entity::Settings);
    }
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn projects_archive(app: AppHandle, state: State<'_, AppState>, id: String, archived: bool) -> AppResult<Project> {
    let p = projects::set_archived(&state.db, &id, archived).await?;
    if archived {
        reset_widget_selection(&app, &state, &id).await?;
    }
    emit_changed(&app, Entity::Projects);
    Ok(p)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn projects_delete(app: AppHandle, state: State<'_, AppState>, id: String, mode: DeleteMode) -> AppResult<()> {
    projects::delete(&state.db, &id, mode).await?;
    reset_widget_selection(&app, &state, &id).await?;
    for e in [Entity::Projects, Entity::Notes, Entity::Tasks, Entity::Kanban] {
        emit_changed(&app, e);
    }
    Ok(())
}
