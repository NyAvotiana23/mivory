//! Bibliotheque audio (PRD 5.7) : liste, stats, integrite, export dataset, deplacement du dossier.
pub mod commands;

use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::{QueryBuilder, Sqlite, SqlitePool};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct AudioItem {
    pub note_id: String,
    pub title: String,
    pub project_id: String,
    pub project_name: String,
    pub project_color: String,
    pub language: Option<String>,
    pub verified: bool,
    pub captured_at: String,
    pub duration_ms: i64,
    pub size_bytes: i64,
    pub path: String,
    pub input_device: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct AudioFilters {
    pub language: Option<String>,
    pub project_id: Option<String>,
    pub min_duration_ms: Option<i64>,
    pub max_duration_ms: Option<i64>,
    /// YYYY-MM-DD (jour local, inclus)
    pub from: Option<String>,
    pub to: Option<String>,
    pub verified_only: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct AudioStats {
    pub count: i64,
    pub total_bytes: i64,
    pub total_duration_ms: i64,
    pub free_bytes: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct IntegrityIssue {
    pub note_id: String,
    pub path: String,
    /// missing | mismatch
    pub problem: String,
}

#[derive(Debug, Serialize)]
pub struct ExportResult {
    pub exported: usize,
    pub skipped: usize,
    pub path: String,
}

#[derive(Debug, Deserialize)]
pub struct ExportOpts {
    /// Dossier de destination, ou fichier .zip si `zip`.
    pub dest: String,
    pub zip: bool,
    #[serde(flatten)]
    pub filters: AudioFilters,
}

const SELECT: &str = "SELECT n.id AS note_id,
        CASE WHEN n.title = '' THEN substr(n.content_md, 1, 60) ELSE n.title END AS title,
        n.project_id, p.name AS project_name, p.color AS project_color, n.language,
        n.transcript_verified AS verified, n.captured_at, a.duration_ms, a.size_bytes, a.path, a.input_device
    FROM audio_files a JOIN notes n ON n.id = a.note_id JOIN projects p ON p.id = n.project_id
    WHERE n.deleted_at IS NULL";

pub async fn list(db: &SqlitePool, f: &AudioFilters) -> AppResult<Vec<AudioItem>> {
    let mut q = QueryBuilder::<Sqlite>::new(SELECT);
    if let Some(l) = f.language.as_deref().filter(|s| !s.is_empty()) {
        q.push(" AND n.language = ").push_bind(l.to_string());
    }
    if let Some(p) = f.project_id.as_deref().filter(|s| !s.is_empty()) {
        q.push(" AND n.project_id = ").push_bind(p.to_string());
    }
    if let Some(m) = f.min_duration_ms {
        q.push(" AND a.duration_ms >= ").push_bind(m);
    }
    if let Some(m) = f.max_duration_ms {
        q.push(" AND a.duration_ms <= ").push_bind(m);
    }
    // Comparaison sur la date locale : captured_at est en UTC, on decale par `localtime`.
    if let Some(d) = f.from.as_deref().filter(|s| !s.is_empty()) {
        q.push(" AND date(n.captured_at, 'localtime') >= ").push_bind(d.to_string());
    }
    if let Some(d) = f.to.as_deref().filter(|s| !s.is_empty()) {
        q.push(" AND date(n.captured_at, 'localtime') <= ").push_bind(d.to_string());
    }
    if f.verified_only == Some(true) {
        q.push(" AND n.transcript_verified = 1");
    }
    q.push(" ORDER BY n.captured_at DESC");
    Ok(q.build_query_as::<AudioItem>().fetch_all(db).await?)
}

pub async fn stats(db: &SqlitePool, audio_dir: &Path) -> AppResult<AudioStats> {
    let (count, total_bytes, total_duration_ms): (i64, i64, i64) =
        sqlx::query_as("SELECT count(*), coalesce(sum(size_bytes), 0), coalesce(sum(duration_ms), 0) FROM audio_files")
            .fetch_one(db)
            .await?;
    Ok(AudioStats { count, total_bytes, total_duration_ms, free_bytes: free_space(audio_dir) })
}

/// Octets libres du volume contenant `dir` (F-AUD-07). `None` si inconnu.
#[cfg(windows)]
pub fn free_space(dir: &Path) -> Option<u64> {
    use ::windows::core::PCWSTR;
    use ::windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use std::os::windows::ffi::OsStrExt;
    // Le dossier peut ne pas exister encore : on remonte au premier parent existant.
    let mut p = dir;
    while !p.exists() {
        p = p.parent()?;
    }
    let wide: Vec<u16> = p.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    // SAFETY: `wide` est termine par NUL et vit pendant l'appel ; `free` est un u64 valide.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free as *mut u64), None, None).ok()? };
    Some(free)
}

#[cfg(not(windows))]
pub fn free_space(_dir: &Path) -> Option<u64> {
    None
}

/// Chemin absolu d'un fichier audio (les chemins relatifs sont relatifs au dossier audio).
pub fn resolve(path: &str, audio_dir: &Path) -> PathBuf {
    let p = PathBuf::from(path);
    if p.is_absolute() { p } else { audio_dir.join(p) }
}

fn sha256_file(p: &Path) -> std::io::Result<String> {
    let mut f = fs::File::open(p)?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h)?;
    Ok(hex::encode(h.finalize()))
}

/// Fichier manquant ou empreinte differente (F-AUD-06). Lecture disque hors du thread async.
pub async fn integrity_check(db: &SqlitePool, audio_dir: &Path) -> AppResult<Vec<IntegrityIssue>> {
    let rows: Vec<(String, String, Option<String>)> = sqlx::query_as("SELECT note_id, path, sha256 FROM audio_files").fetch_all(db).await?;
    let dir = audio_dir.to_path_buf();
    tokio::task::spawn_blocking(move || {
        rows.into_iter()
            .filter_map(|(note_id, path, sha)| {
                let p = resolve(&path, &dir);
                let problem = if !p.exists() {
                    "missing"
                } else if sha.as_deref().is_some_and(|s| sha256_file(&p).map(|h| !h.eq_ignore_ascii_case(s)).unwrap_or(true)) {
                    "mismatch"
                } else {
                    return None;
                };
                Some(IntegrityIssue { note_id, path, problem: problem.into() })
            })
            .collect()
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))
}

// ---------------------------------------------------------------- export dataset (F-AUD-05)

#[derive(Debug, Clone, sqlx::FromRow)]
struct ExportRow {
    note_id: String,
    path: String,
    text: String,
    language: Option<String>,
    verified: bool,
    duration_ms: i64,
}

/// Contenus `metadata.csv` et `metadata.jsonl` (format Hugging Face `audiofolder`).
/// `file_name` est relatif a la racine du dataset : `data/<note_id>.flac`.
fn metadata(rows: &[ExportRow]) -> AppResult<(String, String)> {
    let mut csv = csv::Writer::from_writer(Vec::new());
    csv.write_record(["file_name", "transcription", "language", "verified", "duration_ms"]).map_err(|e| AppError::Other(e.to_string()))?;
    let mut jsonl = String::new();
    for r in rows {
        let file_name = format!("data/{}.flac", r.note_id);
        let lang = r.language.clone().unwrap_or_default();
        csv.write_record([&file_name, &r.text, &lang, &r.verified.to_string(), &r.duration_ms.to_string()])
            .map_err(|e| AppError::Other(e.to_string()))?;
        jsonl.push_str(&json!({ "file_name": file_name, "transcription": r.text, "language": lang, "verified": r.verified, "duration_ms": r.duration_ms }).to_string());
        jsonl.push('\n');
    }
    let csv = String::from_utf8(csv.into_inner().map_err(|e| AppError::Other(e.to_string()))?).map_err(|e| AppError::Other(e.to_string()))?;
    Ok((csv, jsonl))
}

pub async fn export_dataset(db: &SqlitePool, audio_dir: &Path, opts: ExportOpts) -> AppResult<ExportResult> {
    let ids: Vec<String> = list(db, &opts.filters).await?.into_iter().map(|i| i.note_id).collect();
    let mut rows = Vec::new();
    for id in ids {
        // Texte corrige par l'utilisateur (content_md), a defaut la transcription brute.
        let row: ExportRow = sqlx::query_as(
            "SELECT n.id AS note_id, a.path, CASE WHEN trim(n.content_md) <> '' THEN n.content_md ELSE coalesce(n.transcript, '') END AS text,
                    n.language, n.transcript_verified AS verified, a.duration_ms
             FROM audio_files a JOIN notes n ON n.id = a.note_id WHERE n.id = ?",
        )
        .bind(&id)
        .fetch_one(db)
        .await?;
        rows.push(row);
    }
    let dir = audio_dir.to_path_buf();
    tokio::task::spawn_blocking(move || write_dataset(&dir, &opts.dest, opts.zip, rows))
        .await
        .map_err(|e| AppError::Other(e.to_string()))?
}

fn write_dataset(audio_dir: &Path, dest: &str, as_zip: bool, rows: Vec<ExportRow>) -> AppResult<ExportResult> {
    let (rows, missing): (Vec<_>, Vec<_>) = rows.into_iter().partition(|r| resolve(&r.path, audio_dir).exists());
    let (csv, jsonl) = metadata(&rows)?;
    if as_zip {
        use std::io::Write;
        use zip::write::SimpleFileOptions;
        let mut zw = zip::ZipWriter::new(fs::File::create(dest)?);
        let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored); // FLAC est deja compresse
        let zerr = |e: zip::result::ZipError| AppError::Other(format!("zip: {e}"));
        for r in &rows {
            zw.start_file(format!("data/{}.flac", r.note_id), stored).map_err(zerr)?;
            std::io::copy(&mut fs::File::open(resolve(&r.path, audio_dir))?, &mut zw)?;
        }
        zw.start_file("metadata.csv", SimpleFileOptions::default()).map_err(zerr)?;
        zw.write_all(csv.as_bytes())?;
        zw.start_file("metadata.jsonl", SimpleFileOptions::default()).map_err(zerr)?;
        zw.write_all(jsonl.as_bytes())?;
        zw.finish().map_err(zerr)?;
    } else {
        let root = PathBuf::from(dest);
        fs::create_dir_all(root.join("data"))?;
        for r in &rows {
            fs::copy(resolve(&r.path, audio_dir), root.join("data").join(format!("{}.flac", r.note_id)))?;
        }
        fs::write(root.join("metadata.csv"), csv)?;
        fs::write(root.join("metadata.jsonl"), jsonl)?;
    }
    Ok(ExportResult { exported: rows.len(), skipped: missing.len(), path: dest.to_string() })
}

// ---------------------------------------------------------------- deplacement du dossier (F-AUD-08)

#[derive(Debug, Serialize)]
pub struct MoveResult {
    pub moved: usize,
    pub missing: usize,
}

/// Copie tous les fichiers, verifie leur empreinte, met a jour la base et le parametre, puis supprime les originaux.
/// Refuse pendant un enregistrement : le fichier en cours d'ecriture resterait dans l'ancien dossier.
pub async fn move_dir(state: &AppState, new_dir: &Path) -> AppResult<MoveResult> {
    if new_dir.as_os_str().is_empty() {
        return Err(AppError::invalid("dossier de destination vide"));
    }
    if state.recorder.is_recording() {
        return Err(AppError::invalid("enregistrement en cours : arretez-le avant de deplacer le dossier audio"));
    }
    let old_dir = state.audio_dir();
    fs::create_dir_all(new_dir)?;
    if fs::canonicalize(new_dir)? == fs::canonicalize(&old_dir).unwrap_or(old_dir.clone()) {
        return Err(AppError::invalid("c'est deja le dossier audio actuel"));
    }
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT note_id, path FROM audio_files").fetch_all(&state.db).await?;
    let nd = new_dir.to_path_buf();
    let od = old_dir.clone();
    // (note_id, ancien chemin, nouveau chemin)
    let (plan, missing) = tokio::task::spawn_blocking(move || -> AppResult<(Vec<(String, PathBuf, PathBuf)>, usize)> {
        let mut done: Vec<(String, PathBuf, PathBuf)> = Vec::new();
        let mut missing = 0;
        for (id, path) in rows {
            let src = resolve(&path, &od);
            if !src.exists() {
                missing += 1;
                continue;
            }
            let name = src.file_name().map(|n| n.to_owned()).unwrap_or_else(|| format!("{id}.flac").into());
            let dst = nd.join(name);
            let res = fs::copy(&src, &dst).map_err(AppError::from).and_then(|_| {
                if sha256_file(&src)? == sha256_file(&dst)? { Ok(()) } else { Err(AppError::Other(format!("verification echouee pour {}", dst.display()))) }
            });
            if let Err(e) = res {
                for (_, _, d) in &done {
                    let _ = fs::remove_file(d);
                }
                let _ = fs::remove_file(&dst);
                return Err(e);
            }
            done.push((id, src, dst));
        }
        Ok((done, missing))
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))??;

    let mut tx = state.db.begin().await?;
    for (id, _, dst) in &plan {
        sqlx::query("UPDATE audio_files SET path = ? WHERE note_id = ?").bind(dst.to_string_lossy().into_owned()).bind(id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    state.settings.set("audio.dir", json!(new_dir.to_string_lossy())).await?;
    for (_, src, _) in &plan {
        let _ = fs::remove_file(src);
    }
    Ok(MoveResult { moved: plan.len(), missing })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_columns_and_paths() {
        let rows = vec![
            ExportRow { note_id: "n1".into(), path: "x".into(), text: "Bonjour, \"monde\"".into(), language: Some("fr".into()), verified: true, duration_ms: 1500 },
            ExportRow { note_id: "n2".into(), path: "y".into(), text: "hello".into(), language: None, verified: false, duration_ms: 900 },
        ];
        let (csv, jsonl) = metadata(&rows).unwrap();
        let mut lines = csv.lines();
        assert_eq!(lines.next().unwrap(), "file_name,transcription,language,verified,duration_ms");
        assert_eq!(lines.next().unwrap(), "data/n1.flac,\"Bonjour, \"\"monde\"\"\",fr,true,1500");
        assert_eq!(lines.next().unwrap(), "data/n2.flac,hello,,false,900");
        let first: serde_json::Value = serde_json::from_str(jsonl.lines().next().unwrap()).unwrap();
        assert_eq!(first["file_name"], "data/n1.flac");
        assert_eq!(first["verified"], true);
        assert_eq!(jsonl.lines().count(), 2);
    }

    #[test]
    fn dataset_folder_skips_missing_files() {
        let tmp = std::env::temp_dir().join(format!("ai-note-ds-{}", crate::db::new_id()));
        let audio = tmp.join("audio");
        fs::create_dir_all(&audio).unwrap();
        fs::write(audio.join("a.flac"), b"flac").unwrap();
        let rows = vec![
            ExportRow { note_id: "n1".into(), path: "a.flac".into(), text: "t".into(), language: None, verified: false, duration_ms: 1 },
            ExportRow { note_id: "n2".into(), path: "gone.flac".into(), text: "t".into(), language: None, verified: false, duration_ms: 1 },
        ];
        let out = tmp.join("out");
        let r = write_dataset(&audio, out.to_str().unwrap(), false, rows).unwrap();
        assert_eq!((r.exported, r.skipped), (1, 1));
        assert!(out.join("data/n1.flac").exists() && out.join("metadata.csv").exists() && out.join("metadata.jsonl").exists());
        let _ = fs::remove_dir_all(tmp);
    }
}
