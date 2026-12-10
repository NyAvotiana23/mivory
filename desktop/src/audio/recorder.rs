//! Enregistreur : micro -> PCM progressif (`.pcm.part`, vide toutes les ~1 s) -> FLAC a l'arret (F-CAP-09).
use super::devices::{self, MicCapture};
use super::flac::{self, Encoded, Resample16k};
use crate::app_state::AppState;
use crate::events::{emit_changed, Entity};
use crate::db::{new_id, now};
use crate::error::{AppError, AppResult};
use crate::{notes, projects};
use crate::system::{hotkeys, tray, windows as win};
use serde::Serialize;
use serde_json::json;
use sqlx::SqlitePool;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

/// Au-dela, Echap demande une seconde pression pour annuler (F-CAP-04).
const CANCEL_CONFIRM_AFTER_MS: u64 = 10_000;
const WARN_BEFORE_MAX_S: i64 = 30;

#[derive(Default)]
pub struct Recorder {
    active: Mutex<Option<Active>>,
    starting: AtomicBool,
    test: Mutex<Option<MicCapture>>,
    esc_armed: Mutex<Option<Instant>>,
}

struct Active {
    note_id: String,
    project_id: String,
    started: Instant,
    started_at_ms: i64,
    part: PathBuf,
    flac: PathBuf,
    device: String,
    capture: MicCapture,
    writer: JoinHandle<Result<u64, String>>,
    level: Arc<AtomicU32>,
}

/// Payload de `recording://state`.
#[derive(Debug, Clone, Serialize)]
pub struct RecState {
    pub state: &'static str,
    pub started_at_ms: i64,
    pub elapsed_ms: u64,
    pub level: f32,
    pub project_id: Option<String>,
    pub warning_near_max: bool,
}

impl RecState {
    pub fn idle() -> Self {
        Self { state: "idle", started_at_ms: 0, elapsed_ms: 0, level: 0.0, project_id: None, warning_near_max: false }
    }
}

impl Recorder {
    pub fn is_recording(&self) -> bool {
        self.active.lock().unwrap().is_some()
    }

    fn snapshot(&self, only_note: Option<&str>, max_s: i64) -> Option<RecState> {
        let g = self.active.lock().unwrap();
        let a = g.as_ref()?;
        if only_note.is_some_and(|n| n != a.note_id) {
            return None;
        }
        let elapsed_ms = a.started.elapsed().as_millis() as u64;
        Some(RecState {
            state: "recording",
            started_at_ms: a.started_at_ms,
            elapsed_ms,
            level: f32::from_bits(a.level.load(Ordering::Relaxed)),
            project_id: Some(a.project_id.clone()),
            warning_near_max: max_s > WARN_BEFORE_MAX_S && elapsed_ms as i64 >= (max_s - WARN_BEFORE_MAX_S) * 1000,
        })
    }
}

fn max_seconds(st: &AppState) -> i64 {
    st.settings.get::<i64>("capture.max_duration_min") * 60
}

pub fn current_state(app: &AppHandle) -> RecState {
    let st = app.state::<AppState>();
    st.recorder.snapshot(None, max_seconds(&st)).unwrap_or_else(RecState::idle)
}

fn emit_state(app: &AppHandle, s: &RecState) {
    let _ = app.emit("recording://state", s);
}

fn emit_toast(app: &AppHandle, kind: &str, message: &str, note_id: Option<&str>) {
    let _ = app.emit("toast://show", json!({ "kind": kind, "message": message, "note_id": note_id }));
}

/// Plage « Ne pas deranger » (peut franchir minuit).
fn in_dnd(st: &AppState) -> bool {
    if !st.settings.get::<bool>("notifications.dnd_enabled") {
        return false;
    }
    let parse = |k: &str| chrono::NaiveTime::parse_from_str(&st.settings.get::<String>(k), "%H:%M").ok();
    let (Some(s), Some(e)) = (parse("notifications.dnd_start"), parse("notifications.dnd_end")) else { return false };
    let t = chrono::Local::now().time();
    if s <= e { t >= s && t < e } else { t >= s || t < e }
}

/// Toast Windows (flag `notifications.toasts`, respecte le DND).
fn os_toast(app: &AppHandle, body: &str) {
    let st = app.state::<AppState>();
    if st.cli.safe_mode || !st.settings.flag("notifications.toasts") || in_dnd(&st) {
        return;
    }
    if let Err(e) = app.notification().builder().title("ai-note").body(body).show() {
        tracing::warn!("os toast failed: {e}");
    }
}

fn sound(app: &AppHandle, kind: win::Sound) {
    if app.state::<AppState>().settings.get::<bool>("capture.sounds") {
        win::beep(kind);
    }
}

fn spawn_writer(path: &Path, in_rate: u32, rx: mpsc::Receiver<Vec<f32>>) -> Result<JoinHandle<Result<u64, String>>, String> {
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut rs = Resample16k::new(in_rate)?;
    Ok(std::thread::spawn(move || {
        let mut w = BufWriter::new(file);
        let (mut n, mut last) = (0u64, Instant::now());
        let write = |w: &mut BufWriter<std::fs::File>, f: &[f32]| -> Result<(), String> {
            for s in f {
                w.write_all(&flac::to_i16(*s).to_le_bytes()).map_err(|e| e.to_string())?;
            }
            Ok(())
        };
        for chunk in rx {
            let out = rs.push(&chunk);
            n += out.len() as u64;
            write(&mut w, &out)?;
            if last.elapsed() >= Duration::from_secs(1) {
                w.flush().map_err(|e| e.to_string())?;
                last = Instant::now();
            }
        }
        let tail = rs.finish();
        n += tail.len() as u64;
        write(&mut w, &tail)?;
        w.flush().map_err(|e| e.to_string())?;
        let _ = w.get_ref().sync_all();
        Ok(n)
    }))
}

pub async fn start(app: &AppHandle) -> AppResult<()> {
    let st = app.state::<AppState>();
    if st.recorder.starting.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let r = start_inner(app).await;
    st.recorder.starting.store(false, Ordering::SeqCst);
    r
}

async fn start_inner(app: &AppHandle) -> AppResult<()> {
    let st = app.state::<AppState>();
    if st.recorder.is_recording() {
        return Ok(());
    }
    st.recorder.test.lock().unwrap().take(); // un test de niveau ne doit pas garder le micro
    let project_id = projects::selected_project_id(&st.db, &st.settings).await?;
    let note_id = new_id();
    let local = chrono::Local::now();
    let dir = st.audio_dir().join(local.format("%Y").to_string()).join(local.format("%m").to_string());
    std::fs::create_dir_all(&dir)?;
    let (part, flac_path) = (dir.join(format!("{note_id}.pcm.part")), dir.join(format!("{note_id}.flac")));

    // Ouverture du micro en premier (chemin critique de latence), hors du thread async.
    let (tx, rx) = mpsc::channel::<Vec<f32>>();
    let level = Arc::new(AtomicU32::new(0));
    let lv = level.clone();
    let device: String = st.settings.get("capture.mic_device");
    let capture = tauri::async_runtime::spawn_blocking(move || {
        devices::start(&device, move |d| {
            lv.store(flac::level(d).to_bits(), Ordering::Relaxed);
            let _ = tx.send(d.to_vec());
        })
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?
    .map_err(AppError::Other)?;
    let writer = spawn_writer(&part, capture.sample_rate, rx).map_err(AppError::Other)?;

    let lang: String = st.settings.get("capture.forced_language");
    let forced = lang != "auto";
    let ts = now();
    let ins = sqlx::query(
        "INSERT INTO notes (id, project_id, kind, status, title, language, language_confirmed, captured_at, updated_at)
         VALUES (?,?,'voice','recording','',?,?,?,?)",
    )
    .bind(&note_id)
    .bind(&project_id)
    .bind(forced.then_some(&lang))
    .bind(forced)
    .bind(&ts)
    .bind(&ts)
    .execute(&st.db)
    .await;
    if let Err(e) = ins {
        drop(capture);
        let _ = writer.join();
        let _ = std::fs::remove_file(&part);
        return Err(e.into());
    }

    let device = capture.device.clone();
    *st.recorder.active.lock().unwrap() = Some(Active {
        note_id: note_id.clone(),
        project_id,
        started: Instant::now(),
        started_at_ms: chrono::Utc::now().timestamp_millis(),
        part,
        flac: flac_path,
        device,
        capture,
        writer,
        level,
    });

    // Echap + 1..9 : actifs uniquement pendant l'enregistrement (pas de hook clavier global).
    let n_fav = projects::list(&st.db, false).await.map(|p| p.iter().filter(|p| p.is_favorite).count()).unwrap_or(0);
    hotkeys::register_recording_keys(app, n_fav);

    let s = current_state(app);
    emit_state(app, &s);
    tray::set_tray_recording(app, true, 0);
    win::sync_banner(app, true);
    sound(app, win::Sound::Start);
    emit_changed(app, Entity::Notes);
    spawn_ticker(app.clone(), note_id);
    Ok(())
}

fn spawn_ticker(app: AppHandle, note_id: String) {
    tauri::async_runtime::spawn(async move {
        let mut iv = tokio::time::interval(Duration::from_millis(100));
        let (mut n, mut warned) = (0u32, false);
        loop {
            iv.tick().await;
            let st = app.state::<AppState>();
            let max_s = max_seconds(&st);
            let Some(s) = st.recorder.snapshot(Some(note_id.as_str()), max_s) else { break };
            emit_state(&app, &s);
            tray::set_tray_recording(&app, true, s.elapsed_ms);
            if n % 5 == 0 {
                win::sync_banner(&app, true);
            }
            n += 1;
            if s.warning_near_max && !warned {
                warned = true;
                sound(&app, win::Sound::Warn);
                emit_toast(&app, "warning", "Fin de l'enregistrement dans 30 s", None);
            }
            if s.elapsed_ms as i64 >= max_s * 1000 {
                if let Err(e) = stop(&app).await {
                    tracing::warn!("auto-stop failed: {e}");
                }
                break;
            }
        }
    });
}

fn idle_ui(app: &AppHandle) {
    hotkeys::unregister_recording_keys(app);
    emit_state(app, &RecState::idle());
    tray::set_tray_recording(app, false, 0);
    win::sync_banner(app, false);
}

/// Arret + sauvegarde. Retourne l'id de la note.
pub async fn stop(app: &AppHandle) -> AppResult<Option<String>> {
    let st = app.state::<AppState>();
    let taken = st.recorder.active.lock().unwrap().take();
    let Some(a) = taken else { return Ok(None) };
    let Active { note_id, project_id, part, flac: flac_path, device, capture, writer, .. } = a;
    let samples = tauri::async_runtime::spawn_blocking(move || {
        drop(capture); // ferme le micro -> le canal -> le thread d'ecriture termine
        writer.join().ok().and_then(|r| r.ok()).unwrap_or(0)
    })
    .await
    .unwrap_or(0);
    idle_ui(app);
    sound(app, win::Sound::Stop);

    if samples == 0 {
        let _ = std::fs::remove_file(&part);
        sqlx::query("DELETE FROM notes WHERE id = ?").bind(&note_id).execute(&st.db).await?;
        emit_changed(app, Entity::Notes);
        emit_toast(app, "error", "Aucun son enregistré", None);
        return Ok(None);
    }

    let (p, f) = (part.clone(), flac_path.clone());
    let enc = tauri::async_runtime::spawn_blocking(move || flac::pcm_file_to_flac(&p, &f))
        .await
        .map_err(|e| AppError::Other(e.to_string()))?
        .map_err(|e| {
            // Le .part reste sur disque : la recuperation au demarrage reessaiera.
            AppError::Other(format!("encodage FLAC : {e}"))
        })?;
    finalize(&st.db, &note_id, &flac_path, &enc, &device).await?;
    let _ = std::fs::remove_file(&part);
    st.job_notify.notify_one();

    if st.settings.get::<bool>("capture.reset_project_after_note") {
        let _ = st.settings.set("widget.selected_project_id", json!("")).await;
        emit_changed(app, Entity::Settings);
    }
    let _ = app.emit("note://status", json!({ "note_id": note_id, "status": "saved" }));
    emit_changed(app, Entity::Notes);

    notify_saved(app, &project_id, &note_id).await;
    Ok(Some(note_id))
}

/// Toast « Note enregistrée dans <Projet> » (dans l'app + notification Windows).
pub async fn notify_saved(app: &AppHandle, project_id: &str, note_id: &str) {
    let st = app.state::<AppState>();
    let name = projects::get(&st.db, project_id).await.map(|p| p.name).unwrap_or_default();
    let msg = format!("Note enregistrée dans {name}");
    emit_toast(app, "success", &msg, Some(note_id));
    os_toast(app, &msg);
}

/// Statut `saved`, ligne audio_files, job `transcribe` (F-AUD-02). Idempotent.
pub async fn finalize(db: &SqlitePool, note_id: &str, flac: &Path, enc: &Encoded, device: &str) -> AppResult<()> {
    let ts = now();
    let mut tx = db.begin().await?;
    sqlx::query("UPDATE notes SET status = 'saved', updated_at = ? WHERE id = ?").bind(&ts).bind(note_id).execute(&mut *tx).await?;
    sqlx::query(
        "INSERT OR REPLACE INTO audio_files (note_id, path, duration_ms, sample_rate, codec, sha256, input_device, size_bytes, created_at)
         VALUES (?,?,?,16000,'flac',?,?,?,?)",
    )
    .bind(note_id)
    .bind(flac.to_string_lossy().to_string())
    .bind(enc.duration_ms)
    .bind(&enc.sha256)
    .bind(device)
    .bind(enc.size_bytes)
    .bind(&ts)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM jobs WHERE note_id = ? AND kind = 'transcribe' AND status = 'pending'").bind(note_id).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO jobs (id, kind, note_id, status, next_run_at, created_at) VALUES (?, 'transcribe', ?, 'pending', ?, ?)")
        .bind(new_id())
        .bind(note_id)
        .bind(&ts)
        .bind(&ts)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Annulation : l'audio partiel et la note sont supprimes (F-CAP-04).
pub async fn cancel(app: &AppHandle) -> AppResult<()> {
    let st = app.state::<AppState>();
    let taken = st.recorder.active.lock().unwrap().take();
    let Some(a) = taken else { return Ok(()) };
    let (note_id, part) = (a.note_id.clone(), a.part.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let Active { capture, writer, .. } = a;
        drop(capture);
        let _ = writer.join();
    })
    .await
    .ok();
    let _ = std::fs::remove_file(&part);
    sqlx::query("DELETE FROM notes WHERE id = ?").bind(&note_id).execute(&st.db).await?;
    idle_ui(app);
    sound(app, win::Sound::Cancel);
    emit_changed(app, Entity::Notes);
    emit_toast(app, "info", "Enregistrement annulé", None);
    os_toast(app, "Enregistrement annulé");
    Ok(())
}

pub async fn toggle(app: &AppHandle) -> AppResult<()> {
    if app.state::<AppState>().recorder.is_recording() {
        stop(app).await.map(|_| ())
    } else {
        start(app).await
    }
}

/// Echap global (actif seulement pendant l'enregistrement) : confirmation par double pression si > 10 s.
pub async fn on_escape(app: &AppHandle) {
    let st = app.state::<AppState>();
    let Some(s) = st.recorder.snapshot(None, 0) else { return };
    let confirmed = {
        let mut armed = st.recorder.esc_armed.lock().unwrap();
        let ok = armed.is_some_and(|t| t.elapsed() < Duration::from_secs(3));
        *armed = Some(Instant::now());
        ok
    };
    if s.elapsed_ms < CANCEL_CONFIRM_AFTER_MS || confirmed {
        let _ = cancel(app).await;
    } else {
        emit_toast(app, "warning", "Appuyez à nouveau sur Échap pour annuler l'enregistrement", None);
    }
}

/// Change le projet de destination de l'enregistrement en cours (touches 1-9, selecteur du widget).
pub async fn set_project(app: &AppHandle, project_id: &str) -> AppResult<()> {
    let st = app.state::<AppState>();
    let note_id = {
        let g = st.recorder.active.lock().unwrap();
        match g.as_ref() {
            Some(a) => a.note_id.clone(),
            None => return Ok(()),
        }
    };
    notes::move_to_project(&st.db, &note_id, project_id).await?;
    if let Some(a) = st.recorder.active.lock().unwrap().as_mut() {
        a.project_id = project_id.to_string();
    }
    emit_changed(app, Entity::Notes);
    Ok(())
}

/// Touche 1-9 : n-ieme projet favori (meme ordre que le widget).
pub async fn set_project_by_favorite_index(app: &AppHandle, n: usize) {
    let st = app.state::<AppState>();
    let favs: Vec<_> = projects::list(&st.db, false).await.unwrap_or_default().into_iter().filter(|p| p.is_favorite).collect();
    if let Some(p) = favs.get(n.saturating_sub(1)) {
        if set_project(app, &p.id).await.is_ok() {
            emit_toast(app, "info", &format!("Destination : {}", p.name), None);
        }
    }
}

// ---- test de niveau du micro (F-CAP-07) ----

pub fn level_test_start(app: &AppHandle) -> AppResult<()> {
    let st = app.state::<AppState>();
    if st.recorder.is_recording() {
        return Err(AppError::invalid("recording in progress"));
    }
    let device: String = st.settings.get("capture.mic_device");
    let (app2, mut last) = (app.clone(), Instant::now());
    let cap = devices::start(&device, move |d| {
        if last.elapsed() >= Duration::from_millis(80) {
            last = Instant::now();
            let _ = app2.emit("audio://level", json!({ "level": flac::level(d) }));
        }
    })
    .map_err(AppError::Other)?;
    *st.recorder.test.lock().unwrap() = Some(cap);
    Ok(())
}

pub fn level_test_stop(app: &AppHandle) {
    app.state::<AppState>().recorder.test.lock().unwrap().take();
}

// ---- recuperation apres crash (F-CAP-09) ----

fn find_parts(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() && depth < 3 {
            find_parts(&p, depth + 1, out);
        } else if p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(".pcm.part")) {
            out.push(p);
        }
    }
}

/// Encode un `.part` orphelin et rattache l'audio a sa note (creee dans le projet par defaut si absente).
pub async fn recover_part(db: &SqlitePool, part: &Path) -> AppResult<bool> {
    let name = part.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let note_id = name.trim_end_matches(".pcm.part").to_string();
    let flac_path = part.with_file_name(format!("{note_id}.flac"));
    let (p, f) = (part.to_path_buf(), flac_path.clone());
    let enc = tauri::async_runtime::spawn_blocking(move || flac::pcm_file_to_flac(&p, &f)).await.map_err(|e| AppError::Other(e.to_string()))?;
    let Ok(enc) = enc else {
        // Vide ou illisible : rien a sauver.
        let _ = std::fs::remove_file(part);
        sqlx::query("DELETE FROM notes WHERE id = ? AND status = 'recording'").bind(&note_id).execute(db).await?;
        return Ok(false);
    };
    let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM notes WHERE id = ?").bind(&note_id).fetch_optional(db).await?;
    if exists.is_none() {
        let (pid, ts) = (projects::get_default(db).await?.id, now());
        sqlx::query("INSERT INTO notes (id, project_id, kind, status, title, captured_at, updated_at) VALUES (?,?,'voice','recording','',?,?)")
            .bind(&note_id)
            .bind(pid)
            .bind(&ts)
            .bind(&ts)
            .execute(db)
            .await?;
    }
    finalize(db, &note_id, &flac_path, &enc, "").await?;
    let _ = std::fs::remove_file(part);
    Ok(true)
}

/// Au demarrage : recupere tous les `.pcm.part` laisses par un arret brutal.
pub fn spawn_recovery(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let st = app.state::<AppState>();
        let mut parts = Vec::new();
        find_parts(&st.audio_dir(), 0, &mut parts);
        let mut n = 0;
        for p in parts {
            match recover_part(&st.db, &p).await {
                Ok(true) => n += 1,
                Ok(false) => {}
                Err(e) => tracing::warn!("recovery failed for {}: {e}", p.display()),
            }
        }
        if n > 0 {
            st.job_notify.notify_one();
            emit_changed(&app, Entity::Notes);
            emit_toast(&app, "info", &format!("{n} enregistrement(s) récupéré(s) après une interruption"), None);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn recovers_orphan_part_into_saved_note() {
        let db = crate::db::pool::connect_memory().await.unwrap();
        let dir = std::env::temp_dir().join(format!("ainote-rec-{}", std::process::id())).join("2026").join("01");
        std::fs::create_dir_all(&dir).unwrap();
        let note_id = new_id();
        let part = dir.join(format!("{note_id}.pcm.part"));
        let pcm: Vec<u8> = (0..32_000).map(|i| (((i as f32) * 0.05).sin() * 8000.0) as i16).flat_map(|s| s.to_le_bytes()).collect();
        std::fs::write(&part, pcm).unwrap();
        let pid = projects::get_default(&db).await.unwrap().id;
        sqlx::query("INSERT INTO notes (id, project_id, kind, status, captured_at, updated_at) VALUES (?,?,'voice','recording','t','t')")
            .bind(&note_id).bind(&pid).execute(&db).await.unwrap();

        let mut found = Vec::new();
        find_parts(dir.parent().unwrap().parent().unwrap(), 0, &mut found);
        assert_eq!(found, vec![part.clone()]);
        assert!(recover_part(&db, &part).await.unwrap());

        let status: String = sqlx::query_scalar("SELECT status FROM notes WHERE id = ?").bind(&note_id).fetch_one(&db).await.unwrap();
        assert_eq!(status, "saved");
        let dur: i64 = sqlx::query_scalar("SELECT duration_ms FROM audio_files WHERE note_id = ?").bind(&note_id).fetch_one(&db).await.unwrap();
        assert_eq!(dur, 2000);
        let jobs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM jobs WHERE note_id = ? AND kind = 'transcribe'").bind(&note_id).fetch_one(&db).await.unwrap();
        assert_eq!(jobs, 1);
        assert!(!part.exists() && dir.join(format!("{note_id}.flac")).exists());
        let _ = std::fs::remove_dir_all(dir.parent().unwrap().parent().unwrap());
    }
}
