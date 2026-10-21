//! Couche IPC. Convention : nom de commande = `<domaine>_<action>`, arguments en snake_case
//! (`rename_all = "snake_case"`), erreurs = `AppError` serialisee en chaine.
//! Chaque mutation emet `data://changed` via `emit_changed`.
pub mod ai;
pub mod audio_library;
pub mod capture;
pub mod data;
pub mod digest;
pub mod kanban;
pub mod notes;
pub mod projects;
pub mod settings;
pub mod tasks;

use serde_json::json;
use tauri::{AppHandle, Emitter};

/// `entity` : notes | tasks | projects | settings | kanban
pub fn emit_changed(app: &AppHandle, entity: &str) {
    let _ = app.emit("data://changed", json!({ "entity": entity }));
}
