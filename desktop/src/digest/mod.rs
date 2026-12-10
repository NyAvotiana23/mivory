//! Recapitulatif quotidien (PRD 9.5) : construction depuis la base, envoi SMTP, journal des envois.
pub mod commands;

use crate::app_state::AppState;
use crate::db::now;
use crate::error::{AppError, AppResult};
use crate::mail::render::{self, DNote, DTask, DigestData, Rendered};
use crate::mail::smtp::{self, SmtpConfig};
use chrono::{Duration, Local, NaiveDate, TimeZone};
use serde::Serialize;
use sqlx::SqlitePool;

#[derive(sqlx::FromRow)]
struct TRow {
    title: String,
    priority: i64,
    due_date: Option<String>,
    estimate_min: Option<i64>,
    project_id: String,
    project: String,
    color: String,
}

#[derive(sqlx::FromRow)]
struct NRow {
    title: String,
    project_id: String,
    project: String,
    summary: Option<String>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct DigestLogEntry {
    pub id: i64,
    pub sent_at: String,
    pub status: String,
    pub recipient: Option<String>,
    pub subject: Option<String>,
    pub error: Option<String>,
    pub task_count: i64,
}

pub enum Outcome {
    Sent(String),
    SkippedEmpty,
}

/// Bornes UTC (format base) du jour local `d`.
fn local_day_range(d: NaiveDate) -> (String, String) {
    let at = |d: NaiveDate| {
        let naive = d.and_hms_opt(0, 0, 0).unwrap();
        let local = Local.from_local_datetime(&naive).earliest().unwrap_or_else(|| Local.from_utc_datetime(&naive));
        local.with_timezone(&chrono::Utc).format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
    };
    (at(d), at(d + Duration::days(1)))
}

async fn tasks_q(db: &SqlitePool, cond: &str, order: &str, binds: &[&str]) -> AppResult<Vec<TRow>> {
    let sql = format!(
        "SELECT t.title, t.priority, t.due_date, t.estimate_min, t.project_id, p.name AS project, p.color AS color
         FROM tasks t JOIN projects p ON p.id = t.project_id
         WHERE t.deleted_at IS NULL AND p.deleted_at IS NULL AND t.status NOT IN ('done','cancelled') AND ({cond})
         ORDER BY {order}"
    );
    let mut q = sqlx::query_as::<_, TRow>(&sql);
    for b in binds {
        q = q.bind(*b);
    }
    Ok(q.fetch_all(db).await?)
}

fn to_tasks(rows: Vec<TRow>, projects: &[String]) -> Vec<DTask> {
    rows.into_iter()
        .filter(|r| projects.is_empty() || projects.contains(&r.project_id))
        .map(|r| DTask { title: r.title, project: r.project, color: r.color, priority: r.priority, due: r.due_date, estimate_min: r.estimate_min })
        .collect()
}

async fn notes_q(db: &SqlitePool, cond: &str, binds: &[&str], projects: &[String]) -> AppResult<Vec<DNote>> {
    let sql = format!(
        "SELECT CASE WHEN n.title = '' THEN substr(n.content_md, 1, 60) ELSE n.title END AS title,
                n.project_id, p.name AS project, a.summary
         FROM notes n JOIN projects p ON p.id = n.project_id LEFT JOIN note_analysis a ON a.note_id = n.id
         WHERE n.deleted_at IS NULL AND ({cond}) ORDER BY n.captured_at"
    );
    let mut q = sqlx::query_as::<_, NRow>(&sql);
    for b in binds {
        q = q.bind(*b);
    }
    Ok(q.fetch_all(db)
        .await?
        .into_iter()
        .filter(|r| projects.is_empty() || projects.contains(&r.project_id))
        .map(|r| {
            // Resume d'une ligne.
            let one_line = r.summary.unwrap_or_default().lines().next().unwrap_or("").chars().take(140).collect::<String>();
            DNote { title: r.title, project: r.project, summary: one_line }
        })
        .collect())
}

/// Construit le contenu pour le jour local `today` en respectant `digest.sections` et `digest.projects`.
pub async fn build(state: &AppState, today: NaiveDate) -> AppResult<DigestData> {
    let db = &state.db;
    let sections: Vec<String> = state.settings.get("digest.sections");
    let projects: Vec<String> = state.settings.get("digest.projects");
    let on = |k: &str| sections.iter().any(|s| s == k);
    let day = today.format("%Y-%m-%d").to_string();
    let week = (today + Duration::days(7)).format("%Y-%m-%d").to_string();
    let (y_start, y_end) = local_day_range(today - Duration::days(1));

    let mut d = DigestData {
        date: today,
        english: state.settings.get::<String>("app.ui_language") == "en",
        show_stats: on("stats"),
        ..Default::default()
    };
    if on("overdue") {
        d.overdue = to_tasks(tasks_q(db, "t.due_date < ?", "t.priority, t.due_date", &[&day]).await?, &projects);
    }
    if on("today") {
        let cond = "t.due_date = ?1 OR (t.planned_date = ?1 AND (t.due_date IS NULL OR t.due_date >= ?1))";
        d.today = to_tasks(tasks_q(db, cond, "p.name, t.priority, t.position", &[&day]).await?, &projects);
    }
    if on("upcoming") {
        let cond = "t.due_date > ?1 AND t.due_date <= ?2 AND (t.planned_date IS NULL OR t.planned_date <> ?1)";
        d.upcoming = to_tasks(tasks_q(db, cond, "t.due_date, t.priority", &[&day, &week]).await?, &projects);
    }
    if on("ai_created") {
        let last: Option<String> = sqlx::query_scalar("SELECT max(sent_at) FROM digest_log WHERE status = 'sent'").fetch_one(db).await?;
        let since = last.unwrap_or_else(|| (chrono::Utc::now() - Duration::hours(24)).format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string());
        d.ai_created = to_tasks(tasks_q(db, "t.origin = 'ai' AND t.created_at > ?", "t.created_at", &[&since]).await?, &projects);
    }
    if on("notes_yesterday") {
        d.notes_yesterday = notes_q(db, "n.captured_at >= ? AND n.captured_at < ?", &[&y_start, &y_end], &projects).await?;
    }
    if on("errors") {
        d.errors = notes_q(db, "n.status IN ('error_stt','error_llm')", &[], &projects).await?;
    }
    if on("stats") {
        d.done_yesterday =
            sqlx::query_scalar("SELECT count(*) FROM tasks WHERE deleted_at IS NULL AND completed_at >= ? AND completed_at < ?")
                .bind(&y_start)
                .bind(&y_end)
                .fetch_one(db)
                .await?;
        d.notes_captured_yesterday =
            sqlx::query_scalar("SELECT count(*) FROM notes WHERE deleted_at IS NULL AND captured_at >= ? AND captured_at < ?")
                .bind(&y_start)
                .bind(&y_end)
                .fetch_one(db)
                .await?;
    }
    Ok(d)
}

pub async fn preview(state: &AppState) -> AppResult<Rendered> {
    Ok(render::render(&build(state, Local::now().date_naive()).await?))
}

fn recipient(state: &AppState) -> String {
    let r: String = state.settings.get("digest.recipient");
    if r.trim().is_empty() { state.settings.get("smtp.username") } else { r }
}

async fn log(db: &SqlitePool, status: &str, to: &str, subject: &str, error: Option<&str>, count: i64) {
    let r = sqlx::query("INSERT INTO digest_log (sent_at, status, recipient, subject, error, task_count) VALUES (?, ?, ?, ?, ?, ?)")
        .bind(now())
        .bind(status)
        .bind(to)
        .bind(subject)
        .bind(error)
        .bind(count)
        .execute(db)
        .await;
    if let Err(e) = r {
        tracing::warn!("digest_log insert failed: {e}");
    }
}

/// Une tentative d'envoi, journalisee (F-NOTIF-08). `manual` : ignore "ne pas envoyer si vide".
pub async fn send(state: &AppState, manual: bool) -> AppResult<Outcome> {
    let r = preview(state).await?;
    let to = recipient(state);
    if !manual && r.is_empty && state.settings.get::<bool>("digest.skip_if_empty") {
        log(&state.db, "skipped", &to, &r.subject, None, 0).await;
        return Ok(Outcome::SkippedEmpty);
    }
    let res = async {
        if to.trim().is_empty() {
            return Err(AppError::invalid("aucun destinataire"));
        }
        let cfg = SmtpConfig::load(state)?;
        smtp::send(&cfg, &to, &r.subject, &r.html, &r.text).await
    }
    .await;
    match res {
        Ok(()) => {
            log(&state.db, "sent", &to, &r.subject, None, r.task_count).await;
            Ok(Outcome::Sent(r.subject))
        }
        Err(e) => {
            log(&state.db, "error", &to, &r.subject, Some(&e.to_string()), r.task_count).await;
            Err(e)
        }
    }
}

/// E-mail de test (F-NOTIF-02) ; non journalise dans le recapitulatif.
pub async fn send_test(state: &AppState) -> AppResult<String> {
    let to = recipient(state);
    if to.trim().is_empty() {
        return Err(AppError::invalid("aucun destinataire"));
    }
    let cfg = SmtpConfig::load(state)?;
    let en = state.settings.get::<String>("app.ui_language") == "en";
    let (subject, body) = if en {
        ("ai-note — Test e-mail", "Your e-mail settings work. You will receive your daily digest here.")
    } else {
        ("ai-note — E-mail de test", "Tes réglages e-mail fonctionnent. Tu recevras ton récapitulatif quotidien ici.")
    };
    let html = format!("<p style=\"font-family:Segoe UI,Arial,sans-serif;font-size:14px;\">{body}</p>");
    smtp::send(&cfg, &to, subject, &html, body).await?;
    Ok(to)
}

pub async fn log_list(db: &SqlitePool, limit: i64) -> AppResult<Vec<DigestLogEntry>> {
    Ok(sqlx::query_as("SELECT id, sent_at, status, recipient, subject, error, task_count FROM digest_log ORDER BY id DESC LIMIT ?")
        .bind(limit.clamp(1, 500))
        .fetch_all(db)
        .await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_state::{AppPaths, AppState};
    use crate::cli::Cli;
    use crate::db::pool::connect_memory;
    use crate::settings::SettingsStore;
    use serde_json::json;
    use std::sync::Arc;

    async fn state() -> AppState {
        let db = connect_memory().await.unwrap();
        let settings = SettingsStore::load(db.clone()).await.unwrap();
        let paths = AppPaths::from_root(std::env::temp_dir().join("ai-note-test"), std::env::temp_dir().join("ai-note-test-logs"));
        AppState { picked: Default::default(), recorder: Default::default(), db, settings, paths, cli: Cli::default(), job_notify: Arc::new(tokio::sync::Notify::new()) }
    }

    async fn task(db: &SqlitePool, title: &str, prio: i64, due: Option<&str>, planned: Option<&str>) {
        sqlx::query(
            "INSERT INTO tasks (id, project_id, title, priority, due_date, planned_date, created_at, updated_at)
             VALUES (?, '00000000-0000-4000-8000-000000000001', ?, ?, ?, ?, ?, ?)",
        )
        .bind(crate::db::new_id())
        .bind(title)
        .bind(prio)
        .bind(due)
        .bind(planned)
        .bind(now())
        .bind(now())
        .execute(db)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn build_groups_and_respects_sections() {
        let s = state().await;
        let today = NaiveDate::from_ymd_opt(2026, 10, 21).unwrap();
        task(&s.db, "late-low", 4, Some("2026-10-10"), None).await;
        task(&s.db, "late-urgent", 1, Some("2026-10-15"), None).await;
        task(&s.db, "due-today", 3, Some("2026-10-21"), None).await;
        task(&s.db, "planned-today", 2, None, Some("2026-10-21")).await;
        task(&s.db, "soon", 3, Some("2026-10-25"), None).await;
        task(&s.db, "far", 3, Some("2026-12-25"), None).await;

        let d = build(&s, today).await.unwrap();
        assert_eq!(d.overdue.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["late-urgent", "late-low"]);
        assert_eq!(d.today.len(), 2);
        assert_eq!(d.upcoming.len(), 1);
        assert_eq!(d.upcoming[0].title, "soon");
        assert_eq!(d.task_count(), 4);

        s.settings.set("digest.sections", json!(["today"])).await.unwrap();
        let d = build(&s, today).await.unwrap();
        assert!(d.overdue.is_empty() && d.upcoming.is_empty());
        assert_eq!(d.today.len(), 2);

        // projet inexistant dans le filtre : tout est masque
        s.settings.set("digest.projects", json!(["nope"])).await.unwrap();
        assert!(build(&s, today).await.unwrap().is_empty());
    }
}
