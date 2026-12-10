//! Dialogues natifs de fichier ouverts cote Rust (S3). Le chemin choisi est enregistre dans
//! `AppState.picked` ; les commandes sensibles (sauvegarde, export, import) le consomment ensuite.
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use serde::Deserialize;
use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_dialog::{DialogExt, FilePath};

#[derive(Debug, Deserialize)]
pub struct Filter {
    pub name: String,
    pub extensions: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PickRequest {
    /// Fichier a ecrire.
    Save { default_name: String, filter: Option<Filter> },
    /// Fichier existant a lire.
    Open { filter: Option<Filter> },
    /// Dossier.
    Folder,
}

/// Ouvre le dialogue, modal sur la fenetre appelante. `None` si l'utilisateur annule.
#[tauri::command(rename_all = "snake_case")]
pub async fn dialog_pick(app: AppHandle, window: WebviewWindow, state: State<'_, AppState>, request: PickRequest) -> AppResult<Option<String>> {
    let (tx, rx) = tokio::sync::oneshot::channel::<Option<FilePath>>();
    let done = move |p: Option<FilePath>| {
        let _ = tx.send(p);
    };
    let with_filter = |b: tauri_plugin_dialog::FileDialogBuilder<tauri::Wry>, f: Option<Filter>| match f {
        Some(f) => {
            let ext: Vec<&str> = f.extensions.iter().map(String::as_str).collect();
            b.add_filter(f.name, &ext)
        }
        None => b,
    };
    let dialog = app.dialog().file().set_parent(&window);
    match request {
        PickRequest::Save { default_name, filter } => with_filter(dialog, filter).set_file_name(default_name).save_file(done),
        PickRequest::Open { filter } => with_filter(dialog, filter).pick_file(done),
        PickRequest::Folder => dialog.pick_folder(done),
    }
    let Some(picked) = rx.await.map_err(|e| AppError::Other(e.to_string()))? else { return Ok(None) };
    let path = picked.into_path().map_err(|e| AppError::Other(e.to_string()))?;
    let shown = path.to_string_lossy().into_owned();
    state.picked.grant(path);
    Ok(Some(shown))
}
