//! Commandes IA : profils, test, relance, prompt, dictionnaire, etat de la file.
use crate::events::{emit_changed, Entity};
use crate::ai::registry::{self, Profile};
use crate::ai::{chunking, LlmRequest, SttRequest};
use crate::app_state::AppState;
use crate::db::{new_id, now};
use crate::error::{AppError, AppResult};
use crate::jobs::queue::{self, JobsStatus};
use crate::ai::pipeline;
use crate::notes;
use serde::Serialize;
use serde_json::json;
use std::collections::HashMap;
use std::time::Instant;
use tauri::{AppHandle, Emitter, State};

// ---------- profils ----------

#[tauri::command(rename_all = "snake_case")]
pub async fn ai_profiles_list(state: State<'_, AppState>) -> AppResult<Vec<Profile>> {
    registry::list(&state.db).await
}

async fn check_fallback(state: &AppState, p: &Profile) -> AppResult<()> {
    if let Some(f) = p.fallback_profile_id.as_deref().filter(|f| !f.is_empty()) {
        let fb = registry::get(&state.db, f).await?;
        if fb.step != p.step || fb.id == p.id {
            return Err(AppError::invalid("fallback must be another profile of the same step"));
        }
    }
    Ok(())
}

fn normalize(mut p: Profile) -> Profile {
    p.model = p.model.trim().to_string();
    p.base_url = p.base_url.map(|u| u.trim().to_string()).filter(|u| !u.is_empty());
    p.secret_ref = p.secret_ref.filter(|s| !s.is_empty());
    p.fallback_profile_id = p.fallback_profile_id.filter(|s| !s.is_empty());
    p
}

async fn write(state: &AppState, p: &Profile, insert: bool) -> AppResult<()> {
    let sql = if insert {
        "INSERT INTO ai_profiles (step, kind, base_url, model, secret_ref, params, fallback_profile_id, id) VALUES (?,?,?,?,?,?,?,?)"
    } else {
        "UPDATE ai_profiles SET step=?, kind=?, base_url=?, model=?, secret_ref=?, params=?, fallback_profile_id=? WHERE id=?"
    };
    let r = sqlx::query(sql)
        .bind(&p.step).bind(&p.kind).bind(&p.base_url).bind(&p.model).bind(&p.secret_ref)
        .bind(p.params.to_string()).bind(&p.fallback_profile_id).bind(&p.id)
        .execute(&state.db).await?;
    if !insert && r.rows_affected() == 0 {
        return Err(AppError::not_found(format!("ai profile {}", p.id)));
    }
    Ok(())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn ai_profiles_create(app: AppHandle, state: State<'_, AppState>, profile: Profile) -> AppResult<Profile> {
    let mut p = normalize(profile);
    if p.id.trim().is_empty() {
        p.id = format!("p-{}", &new_id()[..8]);
    }
    registry::validate(&p)?;
    check_fallback(&state, &p).await?;
    write(&state, &p, true).await?;
    emit_changed(&app, Entity::Settings);
    registry::get(&state.db, &p.id).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn ai_profiles_update(app: AppHandle, state: State<'_, AppState>, profile: Profile) -> AppResult<Profile> {
    let p = normalize(profile);
    registry::validate(&p)?;
    check_fallback(&state, &p).await?;
    write(&state, &p, false).await?;
    emit_changed(&app, Entity::Settings);
    registry::get(&state.db, &p.id).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn ai_profiles_delete(app: AppHandle, state: State<'_, AppState>, id: String) -> AppResult<()> {
    let by_lang: HashMap<String, String> = state.settings.get("ai.stt_profile_by_lang");
    let used = [state.settings.get::<String>("ai.stt_profile"), state.settings.get::<String>("ai.llm_profile")]
        .iter()
        .chain(by_lang.values())
        .any(|u| *u == id);
    if used {
        return Err(AppError::invalid("profile is in use: select another one first"));
    }
    sqlx::query("DELETE FROM ai_profiles WHERE id = ?").bind(&id).execute(&state.db).await?;
    emit_changed(&app, Entity::Settings);
    Ok(())
}

#[derive(Serialize)]
pub struct TestResult {
    pub ok: bool,
    pub latency_ms: u64,
    pub output: Option<String>,
    pub error: Option<String>,
}

/// Envoie 1 s de silence (STT) ou un ping JSON (LLM) et mesure le temps de reponse (F-AI-11).
#[tauri::command(rename_all = "snake_case")]
pub async fn ai_profile_test(state: State<'_, AppState>, id: String) -> AppResult<TestResult> {
    let p = registry::get(&state.db, &id).await?;
    let t0 = Instant::now();
    let res: Result<String, String> = async {
        if p.step == "stt" {
            let stt = registry::build_stt(&p).map_err(|e| e.to_string())?;
            let audio = chunking::encode_flac(&vec![0i32; 16_000], 1, 16, 16_000)?;
            let t = stt.transcribe(SttRequest { audio, language: None, prompt: None }).await.map_err(|e| e.to_string())?;
            Ok(if t.text.is_empty() { "(empty transcript for 1 s of silence)".into() } else { t.text })
        } else {
            let llm = registry::build_llm(&p).map_err(|e| e.to_string())?;
            let req = LlmRequest { system: "Reply with the JSON object {\"ok\": true, \"reply\": \"pong\"}.".into(), user: "ping".into() };
            let v = llm.complete_json(req, &json!({"type": "object"})).await.map_err(|e| e.to_string())?;
            Ok(v.to_string())
        }
    }
    .await;
    let latency_ms = t0.elapsed().as_millis() as u64;
    Ok(match res {
        Ok(output) => TestResult { ok: true, latency_ms, output: Some(output), error: None },
        Err(error) => TestResult { ok: false, latency_ms, output: None, error: Some(error) },
    })
}

// ---------- relance ----------

#[tauri::command(rename_all = "snake_case")]
pub async fn ai_reanalyze(app: AppHandle, state: State<'_, AppState>, note_id: String) -> AppResult<()> {
    let n = notes::get_note(&state.db, &note_id).await?;
    if n.content_md.trim().is_empty() && n.transcript.as_deref().unwrap_or("").trim().is_empty() {
        return Err(AppError::invalid("note has no text"));
    }
    queue::enqueue(&state.db, "analyze", &note_id).await?;
    state.job_notify.notify_one();
    emit_changed(&app, Entity::Notes);
    Ok(())
}

/// « Relancer » apres une erreur (F-AI-05) : reprend a l'etape qui a echoue.
#[tauri::command(rename_all = "snake_case")]
pub async fn ai_retry(app: AppHandle, state: State<'_, AppState>, note_id: String) -> AppResult<()> {
    let n = notes::get_note(&state.db, &note_id).await?;
    let (kind, status) = if n.transcript.is_none() && n.kind == "voice" { ("transcribe", "saved") } else { ("analyze", "transcribed") };
    queue::clear_failed(&state.db, &note_id).await?;
    sqlx::query("UPDATE notes SET status = ?, ai_error = NULL, updated_at = ? WHERE id = ?")
        .bind(status).bind(now()).bind(&note_id).execute(&state.db).await?;
    queue::enqueue(&state.db, kind, &note_id).await?;
    state.job_notify.notify_one();
    let _ = app.emit("note://status", json!({ "note_id": note_id, "status": status }));
    emit_changed(&app, Entity::Notes);
    Ok(())
}

// ---------- analyse manuelle : prompt a copier, reponse a coller ----------

/// Prompt complet (consignes + schema + note) a coller dans une IA externe.
#[tauri::command(rename_all = "snake_case")]
pub async fn ai_manual_prompt(state: State<'_, AppState>, note_id: String) -> AppResult<String> {
    let emit = |_: &str, _: &str| {};
    let p = pipeline::Pipe { db: &state.db, settings: &state.settings, prompts: &state.paths.prompts, emit: &emit };
    pipeline::manual_prompt(&p, &note_id).await.map_err(|e| AppError::invalid(e.message))
}

/// Applique la reponse JSON de l'IA externe : cree les taches comme une analyse automatique. Retourne le nombre de taches creees.
#[tauri::command(rename_all = "snake_case")]
pub async fn ai_manual_apply(app: AppHandle, state: State<'_, AppState>, note_id: String, response: String) -> AppResult<usize> {
    let emit = |id: &str, status: &str| {
        let _ = app.emit("note://status", json!({ "note_id": id, "status": status }));
    };
    let p = pipeline::Pipe { db: &state.db, settings: &state.settings, prompts: &state.paths.prompts, emit: &emit };
    let r = pipeline::apply_manual(&p, &note_id, &response).await.map_err(|e| AppError::invalid(e.message))?;
    emit_changed(&app, Entity::Notes);
    emit_changed(&app, Entity::Tasks);
    Ok(r.tasks_created)
}

// ---------- prompt (F-AI-12) ----------

#[derive(Serialize)]
pub struct PromptInfo {
    pub content: String,
    pub is_default: bool,
    pub default_content: String,
}

fn prompt_info(state: &AppState) -> PromptInfo {
    let content = pipeline::load_prompt(&state.paths.prompts);
    PromptInfo { is_default: content == pipeline::DEFAULT_PROMPT, content, default_content: pipeline::DEFAULT_PROMPT.to_string() }
}

#[tauri::command(rename_all = "snake_case")]
pub fn ai_prompt_get(state: State<'_, AppState>) -> PromptInfo {
    prompt_info(&state)
}

#[tauri::command(rename_all = "snake_case")]
pub fn ai_prompt_set(state: State<'_, AppState>, content: String) -> AppResult<PromptInfo> {
    if content.trim().is_empty() {
        return Err(AppError::invalid("prompt cannot be empty (use reset instead)"));
    }
    std::fs::create_dir_all(&state.paths.prompts)?;
    std::fs::write(pipeline::prompt_path(&state.paths.prompts), content)?;
    Ok(prompt_info(&state))
}

#[tauri::command(rename_all = "snake_case")]
pub fn ai_prompt_reset(state: State<'_, AppState>) -> AppResult<PromptInfo> {
    match std::fs::remove_file(pipeline::prompt_path(&state.paths.prompts)) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    Ok(prompt_info(&state))
}

// ---------- dictionnaire (F-AI-14) ----------

#[tauri::command(rename_all = "snake_case")]
pub async fn dictionary_list(state: State<'_, AppState>) -> AppResult<Vec<String>> {
    Ok(sqlx::query_scalar("SELECT term FROM dictionary ORDER BY term").fetch_all(&state.db).await?)
}

/// Remplace tout le dictionnaire (termes nettoyes, sans doublon).
#[tauri::command(rename_all = "snake_case")]
pub async fn dictionary_set(state: State<'_, AppState>, terms: Vec<String>) -> AppResult<Vec<String>> {
    let mut clean: Vec<String> = terms.iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty() && t.chars().count() <= 80).collect();
    clean.sort();
    clean.dedup();
    clean.truncate(500);
    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM dictionary").execute(&mut *tx).await?;
    for t in &clean {
        sqlx::query("INSERT INTO dictionary (term) VALUES (?)").bind(t).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(clean)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn jobs_status(state: State<'_, AppState>) -> AppResult<JobsStatus> {
    queue::status(&state.db).await
}
