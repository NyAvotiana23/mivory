use crate::events::{emit_changed, Entity};
use crate::app_state::AppState;
use crate::error::AppResult;
use crate::tasks::{self, Dashboard, MoveArgs, MyDay, NewTask, Stats, Subtask, Task, TaskDetail, TaskFilters, TaskPatch};
use tauri::{AppHandle, State};

#[tauri::command(rename_all = "snake_case")]
pub async fn tasks_list(state: State<'_, AppState>, filters: Option<TaskFilters>) -> AppResult<Vec<Task>> {
    tasks::list(&state.db, &filters.unwrap_or_default()).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn tasks_get(state: State<'_, AppState>, id: String) -> AppResult<TaskDetail> {
    tasks::get(&state.db, &id).await
}

/// Creation manuelle : l'origine est toujours `manual`.
#[tauri::command(rename_all = "snake_case")]
pub async fn tasks_create(app: AppHandle, state: State<'_, AppState>, input: NewTask) -> AppResult<Task> {
    let t = tasks::create(&state.db, NewTask { origin: Some("manual".into()), reasoning: None, ..input }).await?;
    emit_changed(&app, Entity::Tasks);
    emit_changed(&app, Entity::Projects);
    Ok(t)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn tasks_update(app: AppHandle, state: State<'_, AppState>, id: String, patch: TaskPatch) -> AppResult<Task> {
    let t = tasks::update(&state.db, &id, patch).await?;
    emit_changed(&app, Entity::Tasks);
    emit_changed(&app, Entity::Projects);
    Ok(t)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn tasks_move(app: AppHandle, state: State<'_, AppState>, id: String, to: MoveArgs) -> AppResult<Task> {
    let t = tasks::move_task(&state.db, &id, to).await?;
    emit_changed(&app, Entity::Tasks);
    Ok(t)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn tasks_delete(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    tasks::delete(&state.db, &id).await?;
    emit_changed(&app, Entity::Tasks);
    emit_changed(&app, Entity::Projects);
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn tasks_restore(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<Task> {
    let t = tasks::restore(&state.db, &id).await?;
    emit_changed(&app, Entity::Tasks);
    emit_changed(&app, Entity::Projects);
    Ok(t)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn subtasks_create(app: AppHandle, state: State<'_, AppState>, task_id: String, title: String) -> AppResult<Subtask> {
    let s = tasks::subtask_create(&state.db, &task_id, &title).await?;
    emit_changed(&app, Entity::Tasks);
    Ok(s)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn subtasks_update(app: AppHandle, state: State<'_, AppState>, id: String, title: Option<String>, done: Option<bool>) -> AppResult<Subtask> {
    let s = tasks::subtask_update(&state.db, &id, title.as_deref(), done).await?;
    emit_changed(&app, Entity::Tasks);
    Ok(s)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn subtasks_delete(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    tasks::subtask_delete(&state.db, &id).await?;
    emit_changed(&app, Entity::Tasks);
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn tasks_link_note(app: AppHandle, state: State<'_, AppState>, task_id: String, note_id: String) -> AppResult<()> {
    tasks::link_note(&state.db, &task_id, &note_id, "reference").await?;
    emit_changed(&app, Entity::Tasks);
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn tasks_unlink_note(app: AppHandle, state: State<'_, AppState>, task_id: String, note_id: String) -> AppResult<()> {
    tasks::unlink_note(&state.db, &task_id, &note_id).await?;
    emit_changed(&app, Entity::Tasks);
    Ok(())
}

/// `date` : YYYY-MM-DD (defaut : aujourd'hui, heure locale).
#[tauri::command(rename_all = "snake_case")]
pub async fn tasks_my_day(state: State<'_, AppState>, date: Option<String>, project_id: Option<String>) -> AppResult<MyDay> {
    tasks::my_day(&state.db, &date.unwrap_or_else(tasks::today), project_id.as_deref()).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn tasks_recent_ai(state: State<'_, AppState>, days: Option<i64>, project_id: Option<String>) -> AppResult<Vec<Task>> {
    tasks::recent_ai(&state.db, days.unwrap_or(7), project_id.as_deref()).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn dashboard_get(state: State<'_, AppState>, project_id: Option<String>, date: Option<String>) -> AppResult<Dashboard> {
    tasks::dashboard(&state.db, project_id.as_deref(), date.as_deref()).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn stats_get(state: State<'_, AppState>, project_id: Option<String>) -> AppResult<Stats> {
    tasks::stats(&state.db, project_id.as_deref()).await
}
