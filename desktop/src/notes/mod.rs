pub mod commands;

use super::tasks::{self, Task};
use crate::db::{new_id, now};
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use sqlx::{QueryBuilder, Sqlite, SqlitePool};
use std::path::Path;

/// Duree de conservation indicative de la corbeille (F-NOTE-08). Aucune purge automatique (L-06).
pub const TRASH_DAYS: i64 = 30;
const VERSION_MIN_INTERVAL_S: i64 = 120;
const VERSION_SIGNIFICANT_CHARS: i64 = 200;
const VERSION_KEEP: i64 = 50;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Note {
    pub id: String,
    pub project_id: String,
    pub kind: String,
    pub status: String,
    pub title: String,
    pub transcript: Option<String>,
    pub content_md: String,
    pub language: Option<String>,
    pub language_confirmed: bool,
    pub transcript_verified: bool,
    pub captured_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
    pub deleted_at: Option<String>,
    pub ai_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct NoteSummary {
    pub id: String,
    pub project_id: String,
    pub kind: String,
    pub status: String,
    pub title: String,
    pub language: Option<String>,
    pub transcript_verified: bool,
    pub captured_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
    pub deleted_at: Option<String>,
    pub ai_error: Option<String>,
    pub summary: Option<String>,
    pub category: Option<String>,
    pub duration_ms: Option<i64>,
    /// Liste : debut de la redaction. Recherche : extrait FTS, correspondances entre \u{1} et \u{2}.
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct AudioFile {
    pub note_id: String,
    pub path: String,
    pub duration_ms: i64,
    pub sample_rate: i64,
    pub codec: String,
    pub sha256: Option<String>,
    pub input_device: Option<String>,
    pub size_bytes: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct NoteAnalysis {
    pub note_id: String,
    pub summary: String,
    pub category: Option<String>,
    pub topics: Json<Vec<String>>,
    pub open_questions: Json<Vec<String>>,
    pub profile_id: Option<String>,
    pub model: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct NoteDetail {
    pub note: Note,
    pub audio: Option<AudioFile>,
    pub analysis: Option<NoteAnalysis>,
    pub tasks: Vec<Task>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct NoteVersion {
    pub id: i64,
    pub note_id: String,
    pub content_md: String,
    pub created_at: String,
}

#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
pub struct NoteFilters {
    pub project_id: Option<String>,
    /// YYYY-MM-DD (inclus)
    pub from: Option<String>,
    pub to: Option<String>,
    pub language: Option<String>,
    pub category: Option<String>,
    pub topic: Option<String>,
    /// voice | text
    pub kind: Option<String>,
    /// statut IA : analyzed, error_llm, ...
    pub status: Option<String>,
    /// true = archivees uniquement ; defaut = non archivees
    pub archived: Option<bool>,
    /// true = corbeille uniquement
    pub trashed: Option<bool>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct EmptyTrashResult {
    pub notes: usize,
    pub audio_files: usize,
    pub tasks: u64,
    pub failed: usize,
}

const SUMMARY_COLS: &str = "n.id, n.project_id, n.kind, n.status, n.title, n.language, n.transcript_verified,
    n.captured_at, n.updated_at, n.archived_at, n.deleted_at, n.ai_error,
    a.summary AS summary, a.category AS category, af.duration_ms AS duration_ms";
const SUMMARY_JOINS: &str = "FROM notes n LEFT JOIN note_analysis a ON a.note_id = n.id LEFT JOIN audio_files af ON af.note_id = n.id";

pub async fn list(db: &SqlitePool, f: &NoteFilters) -> AppResult<Vec<NoteSummary>> {
    let mut q = QueryBuilder::<Sqlite>::new(format!(
        "SELECT {SUMMARY_COLS}, substr(n.content_md, 1, 200) AS snippet {SUMMARY_JOINS} WHERE 1=1"
    ));
    if f.trashed == Some(true) {
        q.push(" AND n.deleted_at IS NOT NULL");
    } else {
        q.push(" AND n.deleted_at IS NULL");
        q.push(if f.archived == Some(true) { " AND n.archived_at IS NOT NULL" } else { " AND n.archived_at IS NULL" });
    }
    if let Some(v) = &f.project_id { q.push(" AND n.project_id = ").push_bind(v); }
    if let Some(v) = &f.from { q.push(" AND substr(n.captured_at,1,10) >= ").push_bind(v); }
    if let Some(v) = &f.to { q.push(" AND substr(n.captured_at,1,10) <= ").push_bind(v); }
    if let Some(v) = &f.language { q.push(" AND n.language = ").push_bind(v); }
    if let Some(v) = &f.kind { q.push(" AND n.kind = ").push_bind(v); }
    if let Some(v) = &f.status { q.push(" AND n.status = ").push_bind(v); }
    if let Some(v) = &f.category { q.push(" AND a.category = ").push_bind(v); }
    if let Some(v) = &f.topic {
        q.push(" AND json_valid(a.topics) AND EXISTS (SELECT 1 FROM json_each(a.topics) j WHERE j.value = ").push_bind(v).push(")");
    }
    q.push(" ORDER BY n.captured_at DESC LIMIT ").push_bind(f.limit.unwrap_or(500).clamp(1, 2000));
    q.push(" OFFSET ").push_bind(f.offset.unwrap_or(0).max(0));
    Ok(q.build_query_as().fetch_all(db).await?)
}

pub async fn get_note(db: &SqlitePool, id: &str) -> AppResult<Note> {
    sqlx::query_as("SELECT * FROM notes WHERE id = ?")
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| AppError::not_found(format!("note {id}")))
}

pub async fn get(db: &SqlitePool, id: &str) -> AppResult<NoteDetail> {
    let note = get_note(db, id).await?;
    let audio = sqlx::query_as("SELECT * FROM audio_files WHERE note_id = ?").bind(id).fetch_optional(db).await?;
    let analysis = sqlx::query_as(
        "SELECT note_id, summary, category, topics, open_questions, profile_id, model, created_at FROM note_analysis WHERE note_id = ?",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    let tasks = tasks::list_for_note(db, id).await?;
    Ok(NoteDetail { note, audio, analysis, tasks })
}

fn title_from(content: &str) -> String {
    let line = content.lines().map(|l| l.trim().trim_start_matches('#').trim()).find(|l| !l.is_empty()).unwrap_or("");
    line.chars().take(60).collect()
}

async fn enqueue_job(db: &SqlitePool, kind: &str, note_id: &str) -> AppResult<()> {
    let ts = now();
    sqlx::query("INSERT INTO jobs (id, kind, note_id, status, next_run_at, created_at) VALUES (?,?,?,'pending',?,?)")
        .bind(new_id()).bind(kind).bind(note_id).bind(&ts).bind(&ts)
        .execute(db).await?;
    Ok(())
}

/// Cree une note texte (statut `transcribed`) et met un job `analyze` en file.
pub async fn create_text(db: &SqlitePool, project_id: &str, content: &str) -> AppResult<Note> {
    if content.trim().is_empty() {
        return Err(AppError::invalid("empty note"));
    }
    super::projects::get(db, project_id).await?;
    let (id, ts) = (new_id(), now());
    sqlx::query(
        "INSERT INTO notes (id, project_id, kind, status, title, content_md, captured_at, updated_at)
         VALUES (?,?,'text','transcribed',?,?,?,?)",
    )
    .bind(&id).bind(project_id).bind(title_from(content)).bind(content).bind(&ts).bind(&ts)
    .execute(db).await?;
    enqueue_job(db, "analyze", &id).await?;
    get_note(db, &id).await
}

fn age_secs(rfc3339: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(rfc3339)
        .map(|t| (chrono::Utc::now() - t.with_timezone(&chrono::Utc)).num_seconds())
        .unwrap_or(i64::MAX)
}

/// Sauvegarde `prev` dans l'historique si le dernier instantane est ancien (>= 2 min),
/// si le texte a beaucoup change, ou si `force` (F-NOTE-04).
async fn maybe_snapshot(db: &SqlitePool, note_id: &str, prev: &str, force: bool) -> AppResult<()> {
    if prev.is_empty() {
        return Ok(());
    }
    let last: Option<(String, String)> =
        sqlx::query_as("SELECT content_md, created_at FROM note_versions WHERE note_id = ? ORDER BY id DESC LIMIT 1")
            .bind(note_id).fetch_optional(db).await?;
    let due = force
        || match &last {
            None => true,
            Some((c, at)) => {
                age_secs(at) >= VERSION_MIN_INTERVAL_S
                    || (prev.chars().count() as i64 - c.chars().count() as i64).abs() >= VERSION_SIGNIFICANT_CHARS
            }
        };
    if !due || last.as_ref().is_some_and(|(c, _)| c == prev) {
        return Ok(());
    }
    sqlx::query("INSERT INTO note_versions (note_id, content_md, created_at) VALUES (?,?,?)")
        .bind(note_id).bind(prev).bind(now()).execute(db).await?;
    sqlx::query("DELETE FROM note_versions WHERE note_id = ? AND id NOT IN (SELECT id FROM note_versions WHERE note_id = ? ORDER BY id DESC LIMIT ?)")
        .bind(note_id).bind(note_id).bind(VERSION_KEEP).execute(db).await?;
    Ok(())
}

/// Autosave de la redaction. La transcription n'est jamais touchee (L-03).
pub async fn update_content(db: &SqlitePool, id: &str, content: &str) -> AppResult<Note> {
    let cur = get_note(db, id).await?;
    if cur.content_md == content {
        return Ok(cur);
    }
    maybe_snapshot(db, id, &cur.content_md, false).await?;
    // Le titre IA est conserve ; un titre vide (note sans analyse) suit la premiere ligne.
    let title = if cur.title.is_empty() { title_from(content) } else { cur.title };
    sqlx::query("UPDATE notes SET content_md = ?, title = ?, updated_at = ? WHERE id = ?")
        .bind(content).bind(title).bind(now()).bind(id).execute(db).await?;
    get_note(db, id).await
}

pub async fn list_versions(db: &SqlitePool, note_id: &str) -> AppResult<Vec<NoteVersion>> {
    Ok(sqlx::query_as("SELECT * FROM note_versions WHERE note_id = ? ORDER BY id DESC").bind(note_id).fetch_all(db).await?)
}

pub async fn restore_version(db: &SqlitePool, note_id: &str, version_id: i64) -> AppResult<Note> {
    let v: NoteVersion = sqlx::query_as("SELECT * FROM note_versions WHERE id = ? AND note_id = ?")
        .bind(version_id).bind(note_id).fetch_optional(db).await?
        .ok_or_else(|| AppError::not_found(format!("version {version_id}")))?;
    let cur = get_note(db, note_id).await?;
    maybe_snapshot(db, note_id, &cur.content_md, true).await?;
    sqlx::query("UPDATE notes SET content_md = ?, updated_at = ? WHERE id = ?")
        .bind(v.content_md).bind(now()).bind(note_id).execute(db).await?;
    get_note(db, note_id).await
}

/// Deplace une note ; ses taches (source_note_id) suivent (F-NOTE-05).
pub async fn move_to_project(db: &SqlitePool, note_id: &str, project_id: &str) -> AppResult<Note> {
    super::projects::get(db, project_id).await?;
    get_note(db, note_id).await?;
    let (ts, mut tx) = (now(), db.begin().await?);
    sqlx::query("UPDATE notes SET project_id = ?, updated_at = ? WHERE id = ?")
        .bind(project_id).bind(&ts).bind(note_id).execute(&mut *tx).await?;
    sqlx::query(
        "UPDATE tasks SET project_id = ?1, updated_at = ?3, column_id = (SELECT c.id FROM kanban_columns c
           WHERE c.project_id = ?1 AND c.status_key = tasks.status ORDER BY c.position LIMIT 1)
         WHERE source_note_id = ?2",
    )
    .bind(project_id).bind(note_id).bind(&ts).execute(&mut *tx).await?;
    tx.commit().await?;
    get_note(db, note_id).await
}

pub async fn set_archived(db: &SqlitePool, id: &str, archived: bool) -> AppResult<Note> {
    get_note(db, id).await?;
    sqlx::query("UPDATE notes SET archived_at = ?, updated_at = ? WHERE id = ?")
        .bind(archived.then(now)).bind(now()).bind(id).execute(db).await?;
    get_note(db, id).await
}

pub async fn trash(db: &SqlitePool, id: &str) -> AppResult<()> {
    get_note(db, id).await?;
    sqlx::query("UPDATE notes SET deleted_at = ?, updated_at = ? WHERE id = ?")
        .bind(now()).bind(now()).bind(id).execute(db).await?;
    Ok(())
}

/// Sort de la corbeille. Si son projet a ete supprime, la note passe au projet par defaut (L-05).
pub async fn restore(db: &SqlitePool, id: &str) -> AppResult<Note> {
    let n = get_note(db, id).await?;
    sqlx::query("UPDATE notes SET deleted_at = NULL, updated_at = ? WHERE id = ?").bind(now()).bind(id).execute(db).await?;
    let alive: Option<i64> = sqlx::query_scalar("SELECT 1 FROM projects WHERE id = ? AND deleted_at IS NULL")
        .bind(&n.project_id).fetch_optional(db).await?;
    if alive.is_none() {
        let def = super::projects::get_default(db).await?;
        return move_to_project(db, id, &def.id).await;
    }
    get_note(db, id).await
}

/// Vidage explicite de la corbeille : supprime les fichiers audio puis les lignes (L-06).
pub async fn empty_trash(db: &SqlitePool) -> AppResult<EmptyTrashResult> {
    let rows: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT n.id, af.path FROM notes n LEFT JOIN audio_files af ON af.note_id = n.id WHERE n.deleted_at IS NOT NULL",
    )
    .fetch_all(db).await?;
    let (mut notes, mut audio, mut failed) = (0, 0, 0);
    for (id, path) in rows {
        if let Some(p) = path {
            match std::fs::remove_file(Path::new(&p)) {
                Ok(()) => audio += 1,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => {
                    // On garde la note : le prochain vidage reessaiera, l'audio n'est jamais orphelin.
                    tracing::warn!("empty_trash: cannot delete audio for note {id}: {e}");
                    failed += 1;
                    continue;
                }
            }
        }
        sqlx::query("DELETE FROM notes WHERE id = ?").bind(&id).execute(db).await?;
        notes += 1;
    }
    let tasks = sqlx::query("DELETE FROM tasks WHERE deleted_at IS NOT NULL").execute(db).await?.rows_affected();
    sqlx::query(
        "DELETE FROM projects WHERE deleted_at IS NOT NULL AND is_default = 0
           AND NOT EXISTS (SELECT 1 FROM notes WHERE project_id = projects.id)
           AND NOT EXISTS (SELECT 1 FROM tasks WHERE project_id = projects.id)",
    )
    .execute(db).await?;
    Ok(EmptyTrashResult { notes, audio_files: audio, tasks, failed })
}

pub async fn set_verified(db: &SqlitePool, id: &str, verified: bool) -> AppResult<Note> {
    get_note(db, id).await?;
    sqlx::query("UPDATE notes SET transcript_verified = ?, updated_at = ? WHERE id = ?")
        .bind(verified).bind(now()).bind(id).execute(db).await?;
    get_note(db, id).await
}

/// Corrige la langue de la note (confirmee par l'utilisateur).
pub async fn set_language(db: &SqlitePool, id: &str, language: &str) -> AppResult<Note> {
    if !["fr", "mg", "en", "mixed"].contains(&language) {
        return Err(AppError::invalid("language must be fr, mg, en or mixed"));
    }
    get_note(db, id).await?;
    sqlx::query("UPDATE notes SET language = ?, language_confirmed = 1, updated_at = ? WHERE id = ?")
        .bind(language).bind(now()).bind(id).execute(db).await?;
    get_note(db, id).await
}

/// Construit une requete FTS5 sure : chaque mot entre guillemets, prefixe sur le dernier.
pub fn fts_query(input: &str) -> Option<String> {
    let toks: Vec<String> = input
        .split_whitespace()
        .map(|t| t.replace('"', ""))
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{t}\""))
        .collect();
    let mut q = toks.join(" ");
    if q.is_empty() {
        return None;
    }
    q.push('*');
    Some(q)
}

pub async fn search(db: &SqlitePool, query: &str, project_id: Option<&str>, limit: Option<i64>) -> AppResult<Vec<NoteSummary>> {
    let Some(m) = fts_query(query) else { return Ok(vec![]) };
    let mut q = QueryBuilder::<Sqlite>::new(format!(
        "SELECT {SUMMARY_COLS}, snippet(notes_fts, -1, char(1), char(2), '…', 12) AS snippet
         FROM notes_fts JOIN notes n ON n.id = notes_fts.note_id
         LEFT JOIN note_analysis a ON a.note_id = n.id LEFT JOIN audio_files af ON af.note_id = n.id
         WHERE notes_fts MATCH "
    ));
    q.push_bind(m).push(" AND n.deleted_at IS NULL");
    if let Some(p) = project_id { q.push(" AND n.project_id = ").push_bind(p); }
    q.push(" ORDER BY rank LIMIT ").push_bind(limit.unwrap_or(50).clamp(1, 500));
    Ok(q.build_query_as().fetch_all(db).await?)
}

fn md_section(n: &Note, project: &str, a: Option<&NoteAnalysis>, audio: Option<&AudioFile>) -> String {
    let title = if n.title.is_empty() { "(sans titre)" } else { &n.title };
    let mut s = format!("## {title}\n\n*{} · {} · {} · {}*\n\n", n.captured_at, n.kind, n.language.as_deref().unwrap_or("?"), project);
    if let Some(a) = a {
        if !a.summary.is_empty() {
            s.push_str(&format!("> {}\n\n", a.summary.replace('\n', " ")));
        }
    }
    s.push_str(n.content_md.trim());
    s.push_str("\n\n");
    if let Some(af) = audio {
        let url = format!("file:///{}", af.path.replace('\\', "/").replace(' ', "%20"));
        s.push_str(&format!("[Audio]({url})\n\n"));
    }
    s
}

/// Exporte une note ou tout un projet dans un fichier Markdown (F-NOTE-09). Retourne le chemin ecrit.
pub async fn export_markdown(db: &SqlitePool, note_id: Option<&str>, project_id: Option<&str>, dest: &str) -> AppResult<String> {
    let mut out = String::new();
    let ids: Vec<String> = match (note_id, project_id) {
        (Some(n), _) => vec![n.to_string()],
        (None, Some(p)) => {
            let proj = super::projects::get(db, p).await?;
            out.push_str(&format!("# {}\n\n", proj.name));
            sqlx::query_scalar("SELECT id FROM notes WHERE project_id = ? AND deleted_at IS NULL ORDER BY captured_at")
                .bind(p).fetch_all(db).await?
        }
        _ => return Err(AppError::invalid("note_id or project_id required")),
    };
    for id in ids {
        let d = get(db, &id).await?;
        let pname: String = sqlx::query_scalar("SELECT name FROM projects WHERE id = ?").bind(&d.note.project_id).fetch_one(db).await?;
        out.push_str(&md_section(&d.note, &pname, d.analysis.as_ref(), d.audio.as_ref()));
    }
    if let Some(dir) = Path::new(dest).parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(dest, out)?;
    Ok(dest.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::pool::connect_memory;
    use crate::projects;

    #[test]
    fn fts_query_is_safe() {
        assert_eq!(fts_query("  "), None);
        assert_eq!(fts_query("pagi \"api").as_deref(), Some("\"pagi\" \"api\"*"));
    }

    #[tokio::test]
    async fn text_note_search_versions_trash() {
        let db = connect_memory().await.unwrap();
        let def = projects::get_default(&db).await.unwrap();
        let n = create_text(&db, &def.id, "# Pagination API\nAjouter la pagination sur les clients").await.unwrap();
        assert_eq!(n.title, "Pagination API");
        // recherche sans accents
        let hits = search(&db, "paginat", None, None).await.unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(search(&db, "ecole", None, None).await.unwrap().len(), 0);
        // job d'analyse en file
        let jobs: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE note_id = ?").bind(&n.id).fetch_one(&db).await.unwrap();
        assert_eq!(jobs, 1);
        // versions : premier edit snapshot l'original, edits rapproches non
        update_content(&db, &n.id, "version 2").await.unwrap();
        update_content(&db, &n.id, "version 3").await.unwrap();
        let v = list_versions(&db, &n.id).await.unwrap();
        assert_eq!(v.len(), 1);
        restore_version(&db, &n.id, v[0].id).await.unwrap();
        assert!(get_note(&db, &n.id).await.unwrap().content_md.starts_with("# Pagination"));
        assert_eq!(list_versions(&db, &n.id).await.unwrap().len(), 2);
        // corbeille : cachee, restauree, videe
        trash(&db, &n.id).await.unwrap();
        assert!(list(&db, &NoteFilters::default()).await.unwrap().is_empty());
        assert_eq!(search(&db, "paginat", None, None).await.unwrap().len(), 0);
        restore(&db, &n.id).await.unwrap();
        trash(&db, &n.id).await.unwrap();
        let r = empty_trash(&db).await.unwrap();
        assert_eq!(r.notes, 1);
        assert!(get_note(&db, &n.id).await.is_err());
    }
}
