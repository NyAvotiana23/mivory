//! File de jobs persistante (table `jobs`). Un seul worker : pas de verrou applicatif.
use crate::db::{new_id, now};
use crate::error::AppResult;
use chrono::{Duration, Utc};
use serde::Serialize;
use sqlx::SqlitePool;

/// Reessais automatiques apres le premier echec (F-AI-05) : 30 s, 2 min, 8 min.
pub const BACKOFF_S: [i64; 3] = [30, 120, 480];
/// Delai de reprise hors-ligne (F-AI-06) ; ne consomme pas de tentative.
pub const OFFLINE_RETRY_S: i64 = 60;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Job {
    pub id: String,
    pub kind: String,
    pub note_id: Option<String>,
    pub attempts: i64,
}

#[derive(Debug, PartialEq)]
pub enum Failure {
    /// Reessai programme.
    Retry,
    /// Tentatives epuisees.
    Exhausted,
}

fn at(secs: i64) -> String {
    (Utc::now() + Duration::seconds(secs)).format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}

/// Met un job en file (sans doublon pour un meme couple type/note encore en attente ou en cours).
pub async fn enqueue(db: &SqlitePool, kind: &str, note_id: &str) -> AppResult<()> {
    let dup: Option<i64> = sqlx::query_scalar("SELECT 1 FROM jobs WHERE kind = ? AND note_id = ? AND status IN ('pending','running')")
        .bind(kind).bind(note_id).fetch_optional(db).await?;
    if dup.is_some() {
        return Ok(());
    }
    let ts = now();
    sqlx::query("INSERT INTO jobs (id, kind, note_id, status, next_run_at, created_at) VALUES (?,?,?,'pending',?,?)")
        .bind(new_id()).bind(kind).bind(note_id).bind(&ts).bind(&ts).execute(db).await?;
    Ok(())
}

/// Au demarrage : les jobs interrompus reprennent.
pub async fn reset_running(db: &SqlitePool) -> AppResult<()> {
    sqlx::query("UPDATE jobs SET status = 'pending', updated_at = ? WHERE status = 'running'").bind(now()).execute(db).await?;
    Ok(())
}

/// Prend le premier job echu et le marque `running`.
pub async fn claim_due(db: &SqlitePool) -> AppResult<Option<Job>> {
    let job: Option<Job> = sqlx::query_as(
        "SELECT id, kind, note_id, attempts FROM jobs WHERE status = 'pending' AND next_run_at <= ? ORDER BY next_run_at LIMIT 1",
    )
    .bind(now()).fetch_optional(db).await?;
    if let Some(j) = &job {
        sqlx::query("UPDATE jobs SET status = 'running', updated_at = ? WHERE id = ?").bind(now()).bind(&j.id).execute(db).await?;
    }
    Ok(job)
}

pub async fn complete(db: &SqlitePool, id: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM jobs WHERE id = ?").bind(id).execute(db).await?;
    Ok(())
}

/// Echec d'un job. `offline` : reprise dans 60 s sans consommer de tentative.
pub async fn fail(db: &SqlitePool, job: &Job, error: &str, offline: bool) -> AppResult<Failure> {
    let (status, attempts, delay, outcome) = if offline {
        ("pending", job.attempts, OFFLINE_RETRY_S, Failure::Retry)
    } else if (job.attempts as usize) < BACKOFF_S.len() {
        ("pending", job.attempts + 1, BACKOFF_S[job.attempts as usize], Failure::Retry)
    } else {
        ("failed", job.attempts + 1, 0, Failure::Exhausted)
    };
    sqlx::query("UPDATE jobs SET status = ?, attempts = ?, next_run_at = ?, last_error = ?, updated_at = ? WHERE id = ?")
        .bind(status).bind(attempts).bind(at(delay)).bind(error).bind(now()).bind(&job.id).execute(db).await?;
    Ok(outcome)
}

/// Supprime les jobs en echec d'une note (avant « Relancer »).
pub async fn clear_failed(db: &SqlitePool, note_id: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM jobs WHERE note_id = ? AND status = 'failed'").bind(note_id).execute(db).await?;
    Ok(())
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct JobsStatus {
    pub pending: i64,
    pub running: i64,
    pub failed: i64,
}

pub async fn status(db: &SqlitePool) -> AppResult<JobsStatus> {
    Ok(sqlx::query_as(
        "SELECT coalesce(sum(status='pending'),0) AS pending, coalesce(sum(status='running'),0) AS running,
                coalesce(sum(status='failed'),0) AS failed FROM jobs",
    )
    .fetch_one(db).await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::pool::connect_memory;
    use crate::services::{notes, projects};

    async fn setup() -> (SqlitePool, String) {
        let db = connect_memory().await.unwrap();
        let p = projects::get_default(&db).await.unwrap();
        let n = notes::create_text(&db, &p.id, "hello").await.unwrap();
        (db, n.id)
    }

    async fn row(db: &SqlitePool, id: &str) -> (String, i64, String) {
        sqlx::query_as("SELECT status, attempts, next_run_at FROM jobs WHERE id = ?").bind(id).fetch_one(db).await.unwrap()
    }

    #[tokio::test]
    async fn backoff_then_exhausted() {
        let (db, _) = setup().await;
        let mut job = claim_due(&db).await.unwrap().expect("analyze job from create_text");
        assert!(claim_due(&db).await.unwrap().is_none(), "running job is not claimed twice");
        let mut prev = String::new();
        for (i, expect) in BACKOFF_S.iter().enumerate() {
            assert_eq!(fail(&db, &job, "boom", false).await.unwrap(), Failure::Retry);
            let (status, attempts, next) = row(&db, &job.id).await;
            assert_eq!((status.as_str(), attempts), ("pending", i as i64 + 1));
            let wait = (chrono::DateTime::parse_from_rfc3339(&next).unwrap().signed_duration_since(Utc::now())).num_seconds();
            assert!((expect - 2..=*expect).contains(&wait), "wait {wait} vs {expect}");
            assert_ne!(next, prev);
            prev = next;
            // forcer l'echeance pour la boucle suivante
            sqlx::query("UPDATE jobs SET next_run_at = ? WHERE id = ?").bind(now()).bind(&job.id).execute(&db).await.unwrap();
            job = claim_due(&db).await.unwrap().unwrap();
        }
        assert_eq!(fail(&db, &job, "boom", false).await.unwrap(), Failure::Exhausted);
        assert_eq!(row(&db, &job.id).await.0, "failed");
        assert_eq!(status(&db).await.unwrap().failed, 1);
    }

    #[tokio::test]
    async fn offline_does_not_consume_attempts() {
        let (db, _) = setup().await;
        let job = claim_due(&db).await.unwrap().unwrap();
        for _ in 0..10 {
            assert_eq!(fail(&db, &job, "net", true).await.unwrap(), Failure::Retry);
        }
        let (status, attempts, next) = row(&db, &job.id).await;
        assert_eq!((status.as_str(), attempts), ("pending", 0));
        let wait = (chrono::DateTime::parse_from_rfc3339(&next).unwrap().signed_duration_since(Utc::now())).num_seconds();
        assert!((58..=60).contains(&wait));
    }

    #[tokio::test]
    async fn restart_resets_running_and_enqueue_dedupes() {
        let (db, note) = setup().await;
        claim_due(&db).await.unwrap().unwrap();
        assert_eq!(status(&db).await.unwrap().running, 1);
        reset_running(&db).await.unwrap();
        assert_eq!(status(&db).await.unwrap().pending, 1);
        enqueue(&db, "analyze", &note).await.unwrap();
        assert_eq!(status(&db).await.unwrap().pending, 1, "no duplicate analyze job");
        enqueue(&db, "transcribe", &note).await.unwrap();
        assert_eq!(status(&db).await.unwrap().pending, 2);
    }
}
