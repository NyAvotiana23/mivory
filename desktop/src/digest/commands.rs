use crate::events::{emit_changed, Entity};
use crate::app_state::AppState;
use crate::error::AppResult;
use crate::mail::render::Rendered;
use crate::digest::{self, DigestLogEntry, Outcome};
use serde::Serialize;
use tauri::{AppHandle, State};

#[derive(Serialize)]
pub struct SendResult {
    /// sent | skipped_empty
    pub status: &'static str,
    pub subject: Option<String>,
}

/// F-NOTIF-02 : e-mail de test avec les parametres actuels. Retourne le destinataire.
#[tauri::command(rename_all = "snake_case")]
pub async fn mail_send_test(state: State<'_, AppState>) -> AppResult<String> {
    digest::send_test(&state).await
}

/// F-NOTIF-07 : apercu du recapitulatif du jour.
#[tauri::command(rename_all = "snake_case")]
pub async fn digest_preview(state: State<'_, AppState>) -> AppResult<Rendered> {
    digest::preview(&state).await
}

/// F-NOTIF-07 : envoi immediat (ne compte pas pour l'envoi quotidien automatique).
#[tauri::command(rename_all = "snake_case")]
pub async fn digest_send_now(app: AppHandle, state: State<'_, AppState>) -> AppResult<SendResult> {
    let r = digest::send(&state, true).await;
    emit_changed(&app, Entity::Settings);
    Ok(match r? {
        Outcome::Sent(s) => SendResult { status: "sent", subject: Some(s) },
        Outcome::SkippedEmpty => SendResult { status: "skipped_empty", subject: None },
    })
}

/// F-NOTIF-08 : journal des envois, du plus recent au plus ancien.
#[tauri::command(rename_all = "snake_case")]
pub async fn digest_log_list(state: State<'_, AppState>, limit: Option<i64>) -> AppResult<Vec<DigestLogEntry>> {
    digest::log_list(&state.db, limit.unwrap_or(50)).await
}
