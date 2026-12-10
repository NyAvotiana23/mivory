//! Boucle de traitement des jobs : se reveille sur `job_notify` ou toutes les 30 s.
use super::queue::{self, Failure, Job};
use crate::app_state::AppState;
use crate::events::{emit_changed, Entity};
use crate::ai::pipeline::{self, JobError, Pipe};
use chrono::{Local, NaiveTime};
use serde_json::json;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        if let Err(e) = queue::reset_running(&state.db).await {
            tracing::warn!("jobs: cannot reset running jobs: {e}");
        }
        loop {
            loop {
                match queue::claim_due(&state.db).await {
                    Ok(Some(job)) => process(&app, &state, job).await,
                    Ok(None) => break,
                    Err(e) => {
                        tracing::warn!("jobs: claim failed: {e}");
                        break;
                    }
                }
            }
            tokio::select! {
                _ = state.job_notify.notified() => {}
                _ = tokio::time::sleep(Duration::from_secs(30)) => {}
            }
        }
    });
}

async fn process(app: &AppHandle, state: &AppState, job: Job) {
    let Some(note_id) = job.note_id.clone() else {
        let _ = queue::complete(&state.db, &job.id).await;
        return;
    };
    let emit = |id: &str, status: &str| {
        let _ = app.emit("note://status", json!({ "note_id": id, "status": status }));
        emit_changed(app, Entity::Notes);
    };
    let pipe = Pipe { db: &state.db, settings: &state.settings, prompts: &state.paths.prompts, emit: &emit };
    let started = std::time::Instant::now();
    let res: Result<Option<usize>, JobError> = match job.kind.as_str() {
        "transcribe" => pipeline::transcribe(&pipe, &note_id).await.map(|_| None),
        "analyze" => pipeline::analyze(&pipe, &note_id).await.map(|a| Some(a.tasks_created)),
        k => Err(JobError { message: format!("unknown job kind {k}"), offline: false }),
    };
    // Journal : identifiants, type, duree, jamais de contenu (L-07).
    match res {
        Ok(created) => {
            tracing::info!(job = %job.id, kind = %job.kind, note = %note_id, ms = started.elapsed().as_millis() as u64, "job done");
            let _ = queue::complete(&state.db, &job.id).await;
            if let Some(n) = created {
                emit_changed(app, Entity::Tasks);
                let msg = match n {
                    0 => "Note analysée : aucune tâche".to_string(),
                    1 => "Note analysée : 1 tâche créée".to_string(),
                    n => format!("Note analysée : {n} tâches créées"),
                };
                notify(app, state, "success", &msg, &note_id);
            }
        }
        Err(e) => {
            tracing::warn!(job = %job.id, kind = %job.kind, note = %note_id, offline = e.offline, attempts = job.attempts, "job failed");
            let outcome = queue::fail(&state.db, &job, &e.message, e.offline).await;
            let exhausted = matches!(outcome, Ok(Failure::Exhausted));
            let _ = pipeline::settle_failure(&pipe, &job.kind, &note_id, exhausted, &e.message).await;
            if exhausted {
                let what = if job.kind == "transcribe" { "La transcription" } else { "L'analyse" };
                notify(app, state, "error", &format!("{what} a échoué : {}", e.message), &note_id);
            }
        }
    }
    emit_changed(app, Entity::Notes);
}

/// Toast dans l'application (toujours) + toast Windows si autorise (F-NOTIF-01, F-NOTIF-09).
fn notify(app: &AppHandle, state: &AppState, kind: &str, message: &str, note_id: &str) {
    let _ = app.emit("toast://show", json!({ "kind": kind, "message": message, "note_id": note_id }));
    if state.settings.flag("notifications.toasts") && !in_dnd(state, Local::now().time()) {
        let _ = app.notification().builder().title("ai-note").body(message).show();
    }
}

fn in_dnd(state: &AppState, now: NaiveTime) -> bool {
    if !state.settings.get::<bool>("notifications.dnd_enabled") {
        return false;
    }
    let t = |k: &str| NaiveTime::parse_from_str(&state.settings.get::<String>(k), "%H:%M").ok();
    match (t("notifications.dnd_start"), t("notifications.dnd_end")) {
        (Some(s), Some(e)) => within(now, s, e),
        _ => false,
    }
}

/// `now` dans [start, end[, la plage pouvant passer minuit (22:00 -> 07:00).
fn within(now: NaiveTime, start: NaiveTime, end: NaiveTime) -> bool {
    if start <= end { now >= start && now < end } else { now >= start || now < end }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dnd_window_wraps_midnight() {
        let t = |s: &str| NaiveTime::parse_from_str(s, "%H:%M").unwrap();
        assert!(within(t("23:30"), t("22:00"), t("07:00")));
        assert!(within(t("06:59"), t("22:00"), t("07:00")));
        assert!(!within(t("12:00"), t("22:00"), t("07:00")));
        assert!(within(t("13:00"), t("12:00"), t("14:00")));
        assert!(!within(t("14:00"), t("12:00"), t("14:00")));
    }
}
