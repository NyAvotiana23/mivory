//! Pipeline IA : `transcribe` (audio -> texte) puis `analyze` (texte -> JSON -> taches).
//! Ne connait que les traits `SttProvider` / `LlmProvider` et les profils (L-08).
//! Ne logge jamais de contenu de note ni d'audio (L-07).
use crate::{notes, projects, tasks};
use crate::ai::registry::{self, Profile};
use crate::ai::schema::{complete_analysis, Analysis};
use crate::ai::{AiError, LlmRequest, SttRequest};
use crate::db::now;
use crate::error::AppError;
use crate::jobs::queue;
use crate::settings::SettingsStore;
use chrono::{DateTime, FixedOffset, NaiveDate};
use serde_json::Value;
use sqlx::types::Json;
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const DEFAULT_PROMPT: &str = include_str!("../../prompts/analysis.md");

/// Dependances d'un job. `emit(note_id, status)` est appele a chaque changement de statut.
pub struct Pipe<'a> {
    pub db: &'a SqlitePool,
    pub settings: &'a SettingsStore,
    pub prompts: &'a Path,
    pub emit: &'a (dyn Fn(&str, &str) + Send + Sync),
}

#[derive(Debug)]
pub struct JobError {
    pub message: String,
    /// Reseau indisponible : le job est reprogramme sans consommer de tentative.
    pub offline: bool,
}

impl JobError {
    fn msg(m: impl Into<String>) -> Self {
        Self { message: m.into(), offline: false }
    }
}
impl From<AiError> for JobError {
    fn from(e: AiError) -> Self {
        Self { offline: e.is_offline(), message: e.to_string() }
    }
}
impl From<AppError> for JobError {
    fn from(e: AppError) -> Self {
        Self::msg(e.to_string())
    }
}
impl From<sqlx::Error> for JobError {
    fn from(e: sqlx::Error) -> Self {
        Self::msg(e.to_string())
    }
}

#[derive(Debug)]
pub struct Analyzed {
    pub tasks_created: usize,
}

// ---------- prompt (F-AI-12) ----------

pub fn prompt_path(dir: &Path) -> PathBuf {
    dir.join("analysis.md")
}

/// Prompt de l'utilisateur s'il existe et n'est pas vide, sinon le prompt d'origine embarque.
pub fn load_prompt(dir: &Path) -> String {
    std::fs::read_to_string(prompt_path(dir)).ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| DEFAULT_PROMPT.to_string())
}

// ---------- contexte LLM (F-AI-13, F-AI-14, F-PROJ-06) ----------

pub struct PromptCtx<'a> {
    pub now: DateTime<FixedOffset>,
    pub project_name: &'a str,
    pub project_description: &'a str,
    pub note_language: Option<&'a str>,
    /// Valeur du parametre `ai.analysis_language` : fr | en | mg | same_as_note.
    pub analysis_language: &'a str,
    /// (id, titre)
    pub open_tasks: &'a [(String, String)],
    pub dictionary: &'a [String],
    pub text: &'a str,
}

fn lang_name(code: &str) -> &'static str {
    match code {
        "fr" => "French",
        "en" => "English",
        "mg" => "Malagasy",
        "mixed" => "a mix of French, Malagasy and English",
        _ => "the language of the note",
    }
}

pub fn build_user_message(c: &PromptCtx) -> String {
    let analysis = if c.analysis_language == "same_as_note" { lang_name(c.note_language.unwrap_or("")) } else { lang_name(c.analysis_language) };
    let mut s = format!(
        "## Context\n- Current local date and time: {} ({}), UTC offset {}\n- Project: {}\n",
        c.now.format("%Y-%m-%d %H:%M"),
        c.now.format("%A"),
        c.now.format("%:z"),
        c.project_name
    );
    if !c.project_description.trim().is_empty() {
        s.push_str(&format!("- Project description: {}\n", c.project_description.trim()));
    }
    s.push_str(&format!("- Note language: {}\n- Analysis language: {}\n", c.note_language.unwrap_or("unknown"), analysis));
    if !c.dictionary.is_empty() {
        s.push_str(&format!("- Personal dictionary (spell these exactly): {}\n", c.dictionary.join(", ")));
    }
    if c.open_tasks.is_empty() {
        s.push_str("- Open tasks of the project: none\n");
    } else {
        s.push_str("- Open tasks of the project (id | title):\n");
        for (id, title) in c.open_tasks {
            s.push_str(&format!("  - {id} | {title}\n"));
        }
    }
    s.push_str(&format!("\n## Note\n<<<\n{}\n>>>\n", c.text.trim()));
    s
}

// ---------- utilitaires ----------

async fn set_status(p: &Pipe<'_>, note_id: &str, status: &str, error: Option<&str>) -> Result<(), JobError> {
    sqlx::query("UPDATE notes SET status = ?, ai_error = ?, updated_at = ? WHERE id = ?")
        .bind(status).bind(error).bind(now()).bind(note_id).execute(p.db).await?;
    (p.emit)(note_id, status);
    Ok(())
}

/// Profil demande, suivi de son profil de secours si le flag `ai.fallback_enabled` est actif (F-AI-15).
async fn chain(p: &Pipe<'_>, id: &str) -> Result<Vec<Profile>, JobError> {
    let first = registry::get(p.db, id).await?;
    let mut out = vec![];
    if p.settings.flag("ai.fallback_enabled") {
        if let Some(fb) = first.fallback_profile_id.clone() {
            if let Ok(f) = registry::get(p.db, &fb).await {
                out.push(first);
                out.push(f);
                return Ok(out);
            }
        }
    }
    out.push(first);
    Ok(out)
}

async fn dictionary(db: &SqlitePool) -> Result<Vec<String>, JobError> {
    Ok(sqlx::query_scalar("SELECT term FROM dictionary ORDER BY term").fetch_all(db).await?)
}

fn known_lang(l: &str) -> Option<String> {
    let l = l.trim().to_lowercase();
    ["fr", "mg", "en"].contains(&l.as_str()).then_some(l)
}

// ---------- etape 1 : transcription ----------

pub async fn transcribe(p: &Pipe<'_>, note_id: &str) -> Result<(), JobError> {
    let note = notes::get_note(p.db, note_id).await?;
    // L-03 : une transcription existante n'est jamais refaite ni modifiee.
    if note.transcript.is_none() {
        let path: String = sqlx::query_scalar("SELECT path FROM audio_files WHERE note_id = ?")
            .bind(note_id).fetch_optional(p.db).await?
            .ok_or_else(|| JobError::msg("no audio file for this note"))?;
        let audio = tokio::fs::read(&path).await.map_err(|e| JobError::msg(format!("audio file unreadable: {}", e.kind())))?;
        set_status(p, note_id, "transcribing", None).await?;

        // Langue : celle de la note, sinon celle forcee dans les parametres de capture.
        let forced = note.language.as_deref().and_then(known_lang).or_else(|| {
            let f: String = p.settings.get("capture.forced_language");
            known_lang(&f)
        });
        let by_lang: HashMap<String, String> = p.settings.get("ai.stt_profile_by_lang");
        let profile_id = forced.as_ref().and_then(|l| by_lang.get(l).cloned()).filter(|s| !s.is_empty()).unwrap_or_else(|| p.settings.get("ai.stt_profile"));
        let terms = dictionary(p.db).await?;
        let prompt = (!terms.is_empty()).then(|| terms.join(", "));

        let mut last = JobError::msg("no stt profile");
        let mut transcript = None;
        for prof in chain(p, &profile_id).await? {
            let res = match registry::build_stt(&prof) {
                Ok(stt) => stt.transcribe(SttRequest { audio: audio.clone(), language: forced.clone(), prompt: prompt.clone() }).await,
                Err(e) => Err(e),
            };
            match res {
                Ok(t) => {
                    transcript = Some(t);
                    break;
                }
                Err(e) if e.is_offline() => return Err(e.into()),
                Err(e) => last = e.into(),
            }
        }
        let t = transcript.ok_or(last)?;
        let lang = t.language.as_deref().and_then(known_lang);
        sqlx::query(
            "UPDATE notes SET transcript = ?1, content_md = CASE WHEN content_md = '' THEN ?1 ELSE content_md END,
               language = CASE WHEN language_confirmed = 1 THEN language ELSE coalesce(?2, language) END,
               status = 'transcribed', ai_error = NULL, updated_at = ?3 WHERE id = ?4",
        )
        .bind(&t.text).bind(lang).bind(now()).bind(note_id).execute(p.db).await?;
        (p.emit)(note_id, "transcribed");
    }
    queue::enqueue(p.db, "analyze", note_id).await?;
    Ok(())
}

// ---------- etape 2 : analyse ----------

pub async fn analyze(p: &Pipe<'_>, note_id: &str) -> Result<Analyzed, JobError> {
    analyze_at(p, note_id, chrono::Local::now().fixed_offset()).await
}

pub async fn analyze_at(p: &Pipe<'_>, note_id: &str, now_local: DateTime<FixedOffset>) -> Result<Analyzed, JobError> {
    let Some((system, user)) = prompts_for(p, note_id, now_local).await? else {
        set_status(p, note_id, "analyzed", None).await?;
        return Ok(Analyzed { tasks_created: 0 });
    };
    set_status(p, note_id, "analyzing", None).await?;

    let profile_id: String = p.settings.get("ai.llm_profile");
    let mut last = JobError::msg("no llm profile");
    let mut result = None;
    for prof in chain(p, &profile_id).await? {
        let res = match registry::build_llm(&prof) {
            Ok(llm) => complete_analysis(llm.as_ref(), LlmRequest { system: system.clone(), user: user.clone() }).await,
            Err(e) => Err(e),
        };
        match res {
            Ok(r) => {
                result = Some((r, prof));
                break;
            }
            Err(e) if e.is_offline() => return Err(e.into()),
            Err(e) => last = e.into(),
        }
    }
    let ((analysis, raw), prof) = result.ok_or(last)?;
    let note = notes::get_note(p.db, note_id).await?;
    let created = apply(p, &note, &analysis, &raw, &prof.id, &prof.model).await?;
    set_status(p, note_id, "analyzed", None).await?;
    Ok(Analyzed { tasks_created: created })
}

/// (prompt systeme, message utilisateur) de l'analyse d'une note ; `None` si la note n'a pas de texte.
async fn prompts_for(p: &Pipe<'_>, note_id: &str, now_local: DateTime<FixedOffset>) -> Result<Option<(String, String)>, JobError> {
    let note = notes::get_note(p.db, note_id).await?;
    let text = if note.content_md.trim().is_empty() { note.transcript.clone().unwrap_or_default() } else { note.content_md.clone() };
    if text.trim().is_empty() {
        return Ok(None);
    }
    let project = projects::get(p.db, &note.project_id).await?;
    // Les taches IA de cette note qui vont etre remplacees sont exclues du contexte (sinon doublons d'elles-memes).
    let open: Vec<(String, String)> = tasks::list(p.db, &tasks::TaskFilters { project_id: Some(project.id.clone()), limit: Some(100), ..Default::default() })
        .await?
        .into_iter()
        .filter(|t| !(t.source_note_id.as_deref() == Some(note_id) && t.origin == "ai" && !t.user_edited))
        .map(|t| (t.id, t.title))
        .collect();
    let terms = dictionary(p.db).await?;
    let analysis_language: String = p.settings.get("ai.analysis_language");
    let user = build_user_message(&PromptCtx {
        now: now_local,
        project_name: &project.name,
        project_description: &project.description,
        note_language: note.language.as_deref(),
        analysis_language: &analysis_language,
        open_tasks: &open,
        dictionary: &terms,
        text: &text,
    });
    Ok(Some((load_prompt(p.prompts), user)))
}

// ---------- analyse manuelle (copier-coller ou MCP) ----------

/// Prompt complet a coller dans n'importe quelle IA : consignes, schema JSON attendu, contexte et texte de la note.
pub async fn manual_prompt(p: &Pipe<'_>, note_id: &str) -> Result<String, JobError> {
    let (system, user) = prompts_for(p, note_id, chrono::Local::now().fixed_offset()).await?.ok_or_else(|| JobError::msg("note has no text"))?;
    Ok(format!("{system}{}\n\n{user}", crate::ai::json_instructions(&crate::ai::schema::ANALYSIS_SCHEMA)))
}

/// Applique la reponse collee (JSON, eventuellement entoure de texte ou de ```json) : memes regles que l'analyse automatique (L-04).
pub async fn apply_manual(p: &Pipe<'_>, note_id: &str, response: &str) -> Result<Analyzed, JobError> {
    let raw = crate::ai::parse_json_lenient(response)?;
    let analysis = crate::ai::schema::validate(&raw).map_err(|e| JobError::msg(format!("invalid analysis JSON: {e}")))?;
    let note = notes::get_note(p.db, note_id).await?;
    let created = apply(p, &note, &analysis, &raw, "manual", "manual").await?;
    set_status(p, note_id, "analyzed", None).await?;
    Ok(Analyzed { tasks_created: created })
}

fn valid_date(d: &Option<String>) -> Option<String> {
    d.as_ref().filter(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()).cloned()
}

/// Ecrit l'analyse et cree les taches. Idempotent : un job rejoue ne duplique rien (re-analyse, L-04).
async fn apply(p: &Pipe<'_>, note: &notes::Note, a: &Analysis, raw: &Value, profile_id: &str, model: &str) -> Result<usize, JobError> {
    let (db, ts) = (p.db, now());
    // Re-analyse : seules les taches IA non modifiees par l'utilisateur sont remplacees (L-04, F-AI-07).
    sqlx::query("UPDATE tasks SET deleted_at = ?1, updated_at = ?1 WHERE source_note_id = ?2 AND origin = 'ai' AND user_edited = 0 AND deleted_at IS NULL")
        .bind(&ts).bind(&note.id).execute(db).await?;
    sqlx::query("DELETE FROM task_notes WHERE note_id = ? AND relation = 'duplicate'").bind(&note.id).execute(db).await?;

    let status = if p.settings.flag("tasks.auto_accept") { "todo" } else { "proposed" };
    let dedupe = p.settings.flag("tasks.dedupe");
    let mut created = 0;
    for t in &a.tasks {
        if dedupe {
            if let Some(dup) = t.duplicate_of_task_id.as_deref().filter(|d| !d.is_empty()) {
                let open: Option<i64> = sqlx::query_scalar(
                    "SELECT 1 FROM tasks WHERE id = ? AND project_id = ? AND deleted_at IS NULL AND status NOT IN ('done','cancelled')",
                )
                .bind(dup).bind(&note.project_id).fetch_optional(db).await?;
                if open.is_some() {
                    tasks::link_note(db, dup, &note.id, "duplicate").await?;
                    continue;
                }
            }
        }
        tasks::create(db, tasks::NewTask {
            project_id: note.project_id.clone(),
            title: t.title.clone(),
            description: t.description.clone(),
            status: Some(status.into()),
            priority: Some(t.priority.filter(|p| (1..=4).contains(p)).unwrap_or(3)),
            due_date: valid_date(&t.due_date),
            due_time: None,
            planned_date: valid_date(&t.planned_date),
            estimate_min: t.estimate_min.filter(|m| *m >= 0),
            tags: None,
            source_note_id: Some(note.id.clone()),
            origin: Some("ai".into()),
            reasoning: t.reasoning.clone(),
        })
        .await?;
        created += 1;
    }

    sqlx::query(
        "INSERT INTO note_analysis (note_id, summary, category, topics, open_questions, raw_json, profile_id, model, created_at)
         VALUES (?,?,?,?,?,?,?,?,?)
         ON CONFLICT(note_id) DO UPDATE SET summary = excluded.summary, category = excluded.category, topics = excluded.topics,
           open_questions = excluded.open_questions, raw_json = excluded.raw_json, profile_id = excluded.profile_id,
           model = excluded.model, created_at = excluded.created_at",
    )
    .bind(&note.id).bind(&a.summary).bind(&a.category).bind(Json(&a.topics)).bind(Json(&a.open_questions))
    .bind(raw.to_string()).bind(profile_id).bind(model).bind(&ts)
    .execute(db).await?;

    let title: String = a.title.trim().chars().take(80).collect();
    let lang = a.language.as_deref().and_then(|l| (l == "mixed").then(|| l.to_string()).or_else(|| known_lang(l)));
    sqlx::query(
        "UPDATE notes SET title = CASE WHEN ?1 = '' THEN title ELSE ?1 END,
           language = CASE WHEN language_confirmed = 0 AND language IS NULL THEN ?2 ELSE language END, updated_at = ?3 WHERE id = ?4",
    )
    .bind(title).bind(lang).bind(&ts).bind(&note.id).execute(db).await?;
    Ok(created)
}

/// Apres un echec : `exhausted` => `error_*` (bouton « Relancer »), sinon retour a l'etat stable en attente.
pub async fn settle_failure(p: &Pipe<'_>, kind: &str, note_id: &str, exhausted: bool, message: &str) -> Result<(), JobError> {
    let status = match (kind, exhausted) {
        ("transcribe", true) => "error_stt",
        ("transcribe", false) => "saved",
        (_, true) => "error_llm",
        (_, false) => "transcribed",
    };
    set_status(p, note_id, status, Some(message)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::pool::connect_memory;
    use serde_json::json;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn chat(content: &Value) -> ResponseTemplate {
        ResponseTemplate::new(200).set_body_json(json!({"choices": [{"message": {"content": content.to_string()}}]}))
    }

    /// Base en memoire dont les profils LLM pointent vers les serveurs donnes (sans cle).
    async fn setup(primary: &str, backup: &str) -> (SqlitePool, SettingsStore, String, String) {
        let db = connect_memory().await.unwrap();
        for (id, url) in [("llm-default", primary), ("llm-backup", backup)] {
            sqlx::query("UPDATE ai_profiles SET base_url = ?, secret_ref = NULL WHERE id = ?").bind(url).bind(id).execute(&db).await.unwrap();
        }
        let settings = SettingsStore::load(db.clone()).await.unwrap();
        let proj = projects::get_default(&db).await.unwrap();
        let note = notes::create_text(&db, &proj.id, "Appeler Rakoto demain. Acheter du pain.").await.unwrap();
        (db, settings, proj.id, note.id)
    }

    fn pipe<'a>(db: &'a SqlitePool, s: &'a SettingsStore, emit: &'a (dyn Fn(&str, &str) + Send + Sync)) -> Pipe<'a> {
        Pipe { db, settings: s, prompts: Path::new("."), emit }
    }

    fn analysis(tasks: Value) -> Value {
        json!({"title": "Courses et appel", "summary": "s", "category": "tâche", "topics": ["a"], "tasks": tasks})
    }

    #[tokio::test]
    async fn analyze_creates_tasks_then_reanalysis_keeps_user_edits() {
        let srv = MockServer::start().await;
        Mock::given(method("POST")).and(path("/chat/completions")).respond_with(chat(&analysis(json!([
            {"title": "Appeler Rakoto", "priority": 2, "due_date": "2026-10-22", "reasoning": "demain"},
            {"title": "Acheter du pain", "due_date": "pas-une-date"}
        ])))).up_to_n_times(1).mount(&srv).await;
        let (db, settings, proj, note) = setup(&srv.uri(), &srv.uri()).await;
        let events = std::sync::Mutex::new(vec![]);
        let emit = |_: &str, s: &str| events.lock().unwrap().push(s.to_string());
        let p = pipe(&db, &settings, &emit);

        let r = analyze(&p, &note).await.unwrap();
        assert_eq!(r.tasks_created, 2);
        assert_eq!(*events.lock().unwrap(), vec!["analyzing", "analyzed"]);
        let n = notes::get_note(&db, &note).await.unwrap();
        assert_eq!((n.status.as_str(), n.title.as_str()), ("analyzed", "Courses et appel"));
        let ts = tasks::list_for_note(&db, &note).await.unwrap();
        assert_eq!(ts.len(), 2);
        let appel = ts.iter().find(|t| t.title == "Appeler Rakoto").unwrap();
        assert_eq!((appel.origin.as_str(), appel.status.as_str(), appel.priority, appel.due_date.as_deref()), ("ai", "todo", 2, Some("2026-10-22")));
        assert!(ts.iter().find(|t| t.title == "Acheter du pain").unwrap().due_date.is_none(), "invalid date dropped");
        assert_eq!(notes::get(&db, &note).await.unwrap().analysis.unwrap().summary, "s");

        // L'utilisateur modifie la tache "Appeler Rakoto" -> conservee a la re-analyse ; l'autre est remplacee.
        tasks::update(&db, &appel.id, tasks::TaskPatch { title: Some("Appeler Rakoto (urgent)".into()), ..Default::default() }).await.unwrap();
        let srv2 = MockServer::start().await;
        Mock::given(method("POST")).respond_with(chat(&analysis(json!([
            {"title": "Appeler Rakoto", "duplicate_of_task_id": appel.id},
            {"title": "Acheter du pain frais"}
        ])))).mount(&srv2).await;
        sqlx::query("UPDATE ai_profiles SET base_url = ? WHERE id = 'llm-default'").bind(srv2.uri()).execute(&db).await.unwrap();
        let r = analyze(&p, &note).await.unwrap();
        assert_eq!(r.tasks_created, 1, "duplicate of the kept task is only linked");
        let titles: Vec<String> = tasks::list_for_note(&db, &note).await.unwrap().into_iter().map(|t| t.title).collect();
        assert_eq!(titles.len(), 2);
        assert!(titles.contains(&"Appeler Rakoto (urgent)".to_string()) && titles.contains(&"Acheter du pain frais".to_string()));
        let _ = proj;
    }

    #[tokio::test]
    async fn duplicate_of_existing_task_only_links_note() {
        let srv = MockServer::start().await;
        let (db, settings, proj, note) = setup(&srv.uri(), &srv.uri()).await;
        let existing = tasks::create(&db, tasks::NewTask { project_id: proj.clone(), title: "Appeler Rakoto".into(), description: None, status: None, priority: None,
            due_date: None, due_time: None, planned_date: None, estimate_min: None, tags: None, source_note_id: None, origin: None, reasoning: None }).await.unwrap();
        Mock::given(method("POST")).respond_with(chat(&analysis(json!([{"title": "Appeler Rakoto", "duplicate_of_task_id": existing.id}])))).mount(&srv).await;
        let emit = |_: &str, _: &str| {};
        let r = analyze(&pipe(&db, &settings, &emit), &note).await.unwrap();
        assert_eq!(r.tasks_created, 0);
        let linked = tasks::list_for_note(&db, &note).await.unwrap();
        assert_eq!(linked.len(), 1);
        assert_eq!(linked[0].id, existing.id);
        // dedupe desactive : la tache est creee
        settings.set_flag("tasks.dedupe", false).await.unwrap();
        assert_eq!(analyze(&pipe(&db, &settings, &emit), &note).await.unwrap().tasks_created, 1);
    }

    #[tokio::test]
    async fn auto_accept_off_creates_proposed() {
        let srv = MockServer::start().await;
        Mock::given(method("POST")).respond_with(chat(&analysis(json!([{"title": "X"}])))).mount(&srv).await;
        let (db, settings, _, note) = setup(&srv.uri(), &srv.uri()).await;
        settings.set_flag("tasks.auto_accept", false).await.unwrap();
        let emit = |_: &str, _: &str| {};
        analyze(&pipe(&db, &settings, &emit), &note).await.unwrap();
        assert_eq!(tasks::list_for_note(&db, &note).await.unwrap()[0].status, "proposed");
    }

    #[tokio::test]
    async fn invalid_json_then_fallback_profile() {
        let (bad, good) = (MockServer::start().await, MockServer::start().await);
        // Le profil principal renvoie deux fois un JSON invalide (essai + relance), puis on bascule sur le secours.
        Mock::given(method("POST")).respond_with(chat(&json!({"oops": 1}))).mount(&bad).await;
        Mock::given(method("POST")).respond_with(chat(&analysis(json!([])))).mount(&good).await;
        let (db, settings, _, note) = setup(&bad.uri(), &good.uri()).await;
        let emit = |_: &str, _: &str| {};
        let r = analyze(&pipe(&db, &settings, &emit), &note).await.unwrap();
        assert_eq!(r.tasks_created, 0);
        let a = notes::get(&db, &note).await.unwrap().analysis.unwrap();
        assert_eq!(a.profile_id.as_deref(), Some("llm-backup"));
        // sans secours : erreur
        settings.set_flag("ai.fallback_enabled", false).await.unwrap();
        sqlx::query("UPDATE ai_profiles SET base_url = ? WHERE id = 'llm-default'").bind(bad.uri()).execute(&db).await.unwrap();
        let e = analyze(&pipe(&db, &settings, &emit), &note).await.unwrap_err();
        assert!(!e.offline);
    }

    #[tokio::test]
    async fn offline_is_flagged_and_http_error_falls_back() {
        let good = MockServer::start().await;
        Mock::given(method("POST")).respond_with(chat(&analysis(json!([])))).mount(&good).await;
        let (db, settings, _, note) = setup("http://127.0.0.1:9", &good.uri()).await;
        let emit = |_: &str, _: &str| {};
        // hors-ligne : pas de bascule sur le secours, erreur marquee offline
        let e = analyze(&pipe(&db, &settings, &emit), &note).await.unwrap_err();
        assert!(e.offline);
        // erreur HTTP 429 : bascule sur le secours
        let limited = MockServer::start().await;
        Mock::given(method("POST")).respond_with(ResponseTemplate::new(429)).mount(&limited).await;
        sqlx::query("UPDATE ai_profiles SET base_url = ? WHERE id = 'llm-default'").bind(limited.uri()).execute(&db).await.unwrap();
        assert!(analyze(&pipe(&db, &settings, &emit), &note).await.is_ok());
    }

    #[tokio::test]
    async fn failure_settles_status() {
        let (db, settings, _, note) = setup("http://127.0.0.1:9", "http://127.0.0.1:9").await;
        let emit = |_: &str, _: &str| {};
        let p = pipe(&db, &settings, &emit);
        settle_failure(&p, "analyze", &note, false, "net").await.unwrap();
        assert_eq!(notes::get_note(&db, &note).await.unwrap().status, "transcribed");
        settle_failure(&p, "analyze", &note, true, "boom").await.unwrap();
        let n = notes::get_note(&db, &note).await.unwrap();
        assert_eq!((n.status.as_str(), n.ai_error.as_deref()), ("error_llm", Some("boom")));
    }

    #[tokio::test]
    async fn manual_prompt_then_pasted_answer_creates_tasks() {
        let (db, settings, _, note) = setup("http://127.0.0.1:9", "http://127.0.0.1:9").await;
        let emit = |_: &str, _: &str| {};
        let p = pipe(&db, &settings, &emit);
        let prompt = manual_prompt(&p, &note).await.unwrap();
        assert!(prompt.contains("Appeler Rakoto demain") && prompt.contains("JSON schema"));
        assert!(apply_manual(&p, &note, "pas du json").await.is_err());
        assert!(apply_manual(&p, &note, r#"{"title": "t"}"#).await.is_err(), "schema enforced");
        let pasted = format!("Voici :\n```json\n{}\n```", analysis(json!([{"title": "Appeler Rakoto", "priority": 1}])));
        assert_eq!(apply_manual(&p, &note, &pasted).await.unwrap().tasks_created, 1);
        let n = notes::get(&db, &note).await.unwrap();
        assert_eq!((n.note.status.as_str(), n.analysis.unwrap().profile_id.as_deref()), ("analyzed", Some("manual")));
    }

    #[test]
    fn user_message_has_context() {
        let now = DateTime::parse_from_rfc3339("2026-10-21T09:00:00+03:00").unwrap();
        let m = build_user_message(&PromptCtx { now, project_name: "Site", project_description: "refonte", note_language: Some("mg"), analysis_language: "same_as_note",
            open_tasks: &[("id1".into(), "Faire X".into())], dictionary: &["Rakoto".into()], text: "rahampitso" });
        for needle in ["2026-10-21 09:00 (Wednesday)", "+03:00", "Project: Site", "refonte", "Analysis language: Malagasy", "id1 | Faire X", "Rakoto", "<<<\nrahampitso\n>>>"] {
            assert!(m.contains(needle), "missing {needle} in {m}");
        }
    }

    #[test]
    fn prompt_falls_back_to_default() {
        let dir = std::env::temp_dir().join(format!("mivory-prompt-{}", crate::db::new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(load_prompt(&dir), DEFAULT_PROMPT);
        std::fs::write(prompt_path(&dir), "custom").unwrap();
        assert_eq!(load_prompt(&dir), "custom");
        std::fs::write(prompt_path(&dir), "  ").unwrap();
        assert_eq!(load_prompt(&dir), DEFAULT_PROMPT);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
