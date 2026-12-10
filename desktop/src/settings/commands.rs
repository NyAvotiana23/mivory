use crate::events::{emit_changed, Entity};
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::secrets;
use crate::backup;
use crate::settings::flags::{FlagDef, FLAGS};
use crate::settings::registry::{SettingDef, REGISTRY};
use crate::settings::store::{FlagEntry, SettingEntry};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, State};

#[derive(Serialize)]
pub struct Schema {
    pub settings: Vec<SettingDef>,
    pub flags: Vec<FlagDef>,
}

#[derive(Serialize)]
pub struct RuntimeInfo {
    pub version: &'static str,
    pub data_dir: String,
    pub audio_dir: String,
    pub safe_mode: bool,
    pub no_widget: bool,
    pub minimized: bool,
}

#[derive(Serialize)]
pub struct ImportResult {
    pub applied: usize,
    pub skipped: usize,
}

/// Schema (types, defauts, categories) de tous les parametres et flags.
#[tauri::command(rename_all = "snake_case")]
pub fn settings_schema() -> Schema {
    Schema { settings: REGISTRY.clone(), flags: FLAGS.to_vec() }
}

#[tauri::command(rename_all = "snake_case")]
pub fn settings_get_all(state: State<'_, AppState>) -> Vec<SettingEntry> {
    state.settings.all()
}

#[tauri::command(rename_all = "snake_case")]
pub async fn settings_set(app: AppHandle, state: State<'_, AppState>, key: String, value: Value) -> AppResult<Value> {
    let v = state.settings.set(&key, value).await?;
    emit_changed(&app, Entity::Settings);
    crate::system::tray::refresh_labels(&app); // app.ui_language a pu changer
    Ok(v)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn settings_reset(app: AppHandle, state: State<'_, AppState>, key: String) -> AppResult<Value> {
    let v = state.settings.reset(&key).await?;
    emit_changed(&app, Entity::Settings);
    crate::system::tray::refresh_labels(&app); // app.ui_language a pu changer
    Ok(v)
}

#[tauri::command(rename_all = "snake_case")]
pub fn flags_get_all(state: State<'_, AppState>) -> Vec<FlagEntry> {
    state.settings.all_flags()
}

#[tauri::command(rename_all = "snake_case")]
pub async fn flags_set(app: AppHandle, state: State<'_, AppState>, key: String, enabled: bool) -> AppResult<()> {
    state.settings.set_flag(&key, enabled).await?;
    emit_changed(&app, Entity::Settings);
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn flags_reset(app: AppHandle, state: State<'_, AppState>, key: String) -> AppResult<()> {
    state.settings.reset_flag(&key).await?;
    emit_changed(&app, Entity::Settings);
    Ok(())
}

/// Ecrit les parametres modifies + flags dans `path` (JSON, sans secrets) (F-SET-06).
#[tauri::command(rename_all = "snake_case")]
pub fn settings_export(state: State<'_, AppState>, path: String) -> AppResult<()> {
    std::fs::write(state.picked.consume(&path)?, serde_json::to_string_pretty(&state.settings.export())?)?;
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn settings_import(app: AppHandle, state: State<'_, AppState>, path: String) -> AppResult<ImportResult> {
    let data: Value = serde_json::from_str(&std::fs::read_to_string(state.picked.consume(&path)?)?)?;
    let (applied, skipped) = state.settings.import(&data).await?;
    emit_changed(&app, Entity::Settings);
    crate::system::tray::refresh_labels(&app); // app.ui_language a pu changer
    Ok(ImportResult { applied, skipped })
}

fn check_secret_key(key: &str) -> AppResult<()> {
    if secrets::valid_key(key) { Ok(()) } else { Err(AppError::invalid("bad secret key")) }
}

/// Secrets : ecriture / suppression / presence uniquement. La valeur ne revient jamais au frontend.
#[tauri::command(rename_all = "snake_case")]
pub fn secrets_set(key: String, value: String) -> AppResult<()> {
    check_secret_key(&key)?;
    secrets::set(&key, &value)
}

#[tauri::command(rename_all = "snake_case")]
pub fn secrets_delete(key: String) -> AppResult<()> {
    check_secret_key(&key)?;
    secrets::delete(&key)
}

#[tauri::command(rename_all = "snake_case")]
pub fn secrets_has(key: String) -> AppResult<bool> {
    check_secret_key(&key)?;
    secrets::has(&key)
}

/// Jeton du serveur MCP : renvoye au frontend pour etre copie dans la config des clients (seule exception a la regle ci-dessus).
#[tauri::command(rename_all = "snake_case")]
pub fn mcp_token_get() -> AppResult<String> {
    crate::mcp::token()
}

#[tauri::command(rename_all = "snake_case")]
pub fn mcp_token_regenerate() -> AppResult<String> {
    crate::mcp::regenerate_token()
}

#[tauri::command(rename_all = "snake_case")]
pub fn app_runtime_info(state: State<'_, AppState>) -> RuntimeInfo {
    RuntimeInfo {
        version: env!("CARGO_PKG_VERSION"),
        data_dir: state.paths.root.to_string_lossy().into_owned(),
        audio_dir: state.audio_dir().to_string_lossy().into_owned(),
        safe_mode: state.cli.safe_mode,
        no_widget: !state.cli.widget_allowed(),
        minimized: state.cli.minimized,
    }
}

/// Sauvegarde immediate de la base ; retourne le chemin du fichier.
#[tauri::command(rename_all = "snake_case")]
pub async fn backup_now(app: AppHandle, state: State<'_, AppState>) -> AppResult<String> {
    let p = backup::backup_now(&state).await?;
    emit_changed(&app, Entity::Settings);
    Ok(p)
}
