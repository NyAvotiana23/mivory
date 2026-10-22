//! Sauvegarde quotidienne de la base (F-SET-09) : VACUUM INTO, 7 copies conservees.
//! + sauvegarde complete en .zip (base + parametres sans secrets + audio optionnel) et restauration (F-SET-09).
//!
//! Restauration en 2 temps pour ne jamais remplacer une base ouverte :
//! 1. `stage_restore` valide le zip et le copie en `<racine>/restore-pending.zip`, puis l'appli redemarre ;
//! 2. au demarrage, `apply_pending_restore` (avant l'ouverture du pool) met l'ancienne base de cote
//!    (`backups/prerestore-*`) et installe celle du zip ; `finish_restore` (pool ouvert) extrait l'audio
//!    dans le dossier audio courant et corrige les chemins.
use crate::app_state::{AppPaths, AppState};
use crate::error::{AppError, AppResult};
use serde_json::json;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const KEEP: usize = 7;

/// Appelee au demarrage : sauvegarde si la derniere date de plus de 24 h.
pub async fn daily_db_backup(state: &AppState) -> AppResult<()> {
    let last: String = state.settings.get("backup.last_db_backup");
    let fresh = chrono::DateTime::parse_from_rfc3339(&last)
        .map(|t| chrono::Utc::now() - t.with_timezone(&chrono::Utc) < chrono::Duration::hours(24))
        .unwrap_or(false);
    if fresh {
        return Ok(());
    }
    backup_now(state).await?;
    Ok(())
}

pub async fn backup_now(state: &AppState) -> AppResult<String> {
    std::fs::create_dir_all(&state.paths.backups)?;
    let name = format!("ai-note-{}.db", chrono::Local::now().format("%Y%m%d-%H%M%S"));
    let dest = state.paths.backups.join(&name);
    let sql = format!("VACUUM INTO '{}'", dest.to_string_lossy().replace('\'', "''"));
    sqlx::query(&sql).execute(&state.db).await?;
    prune(&state.paths.backups, KEEP);
    state.settings.set("backup.last_db_backup", json!(crate::db::now())).await?;
    tracing::info!("db backup written: {name}");
    Ok(dest.to_string_lossy().into_owned())
}

fn prune(dir: &Path, keep: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<_> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("ai-note-") && n.ends_with(".db")))
        .collect();
    files.sort(); // le nom contient la date : ordre chronologique
    let excess = files.len().saturating_sub(keep);
    for p in files.into_iter().take(excess) {
        let _ = std::fs::remove_file(p);
    }
}

// ---------------------------------------------------------------- zip complet + restauration

const DB_ENTRY: &str = "ai-note.db";
const MANIFEST: &str = "manifest.json";

fn zerr(e: zip::result::ZipError) -> AppError {
    AppError::Other(format!("zip: {e}"))
}

/// Ecrit `dest` (.zip). Les secrets (coffre Windows) n'y sont jamais (L-07).
pub async fn create_zip(state: &AppState, dest: &Path, include_audio: bool) -> AppResult<String> {
    // Instantane coherent de la base, meme en WAL.
    fs::create_dir_all(&state.paths.backups)?;
    let snap = state.paths.backups.join(format!("snapshot-{}.tmp", crate::db::new_id()));
    let sql = format!("VACUUM INTO '{}'", snap.to_string_lossy().replace('\'', "''"));
    sqlx::query(&sql).execute(&state.db).await?;
    let settings = serde_json::to_string_pretty(&state.settings.export())?;
    let audio: Vec<PathBuf> = if include_audio {
        let rows: Vec<(String,)> = sqlx::query_as("SELECT path FROM audio_files").fetch_all(&state.db).await?;
        let dir = state.audio_dir();
        rows.into_iter().map(|(p,)| crate::services::audio_library::resolve(&p, &dir)).filter(|p| p.exists()).collect()
    } else {
        vec![]
    };
    let dest = dest.to_path_buf();
    let snap2 = snap.clone();
    let res = tokio::task::spawn_blocking(move || -> AppResult<String> {
        use zip::write::SimpleFileOptions;
        let mut zw = zip::ZipWriter::new(fs::File::create(&dest)?);
        let deflate = SimpleFileOptions::default();
        let stored = deflate.compression_method(zip::CompressionMethod::Stored);
        zw.start_file(MANIFEST, deflate).map_err(zerr)?;
        let manifest = json!({ "app": "ai-note", "version": env!("CARGO_PKG_VERSION"), "created_at": crate::db::now(), "include_audio": !audio.is_empty() });
        zw.write_all(manifest.to_string().as_bytes())?;
        zw.start_file("settings.json", deflate).map_err(zerr)?;
        zw.write_all(settings.as_bytes())?;
        zw.start_file(DB_ENTRY, deflate).map_err(zerr)?;
        std::io::copy(&mut fs::File::open(&snap2)?, &mut zw)?;
        for p in &audio {
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else { continue };
            zw.start_file(format!("audio/{name}"), stored).map_err(zerr)?;
            std::io::copy(&mut fs::File::open(p)?, &mut zw)?;
        }
        zw.finish().map_err(zerr)?;
        Ok(dest.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))?;
    let _ = fs::remove_file(&snap);
    res
}

fn pending(paths: &AppPaths) -> PathBuf {
    paths.root.join("restore-pending.zip")
}
fn applying(paths: &AppPaths) -> PathBuf {
    paths.root.join("restore-applying.zip")
}

/// Valide le zip (manifeste ai-note + base) et le prepare pour le prochain demarrage.
pub fn stage_restore(paths: &AppPaths, zip_path: &Path) -> AppResult<()> {
    let mut ar = zip::ZipArchive::new(fs::File::open(zip_path)?).map_err(zerr)?;
    let mut m = String::new();
    ar.by_name(MANIFEST).map_err(|_| AppError::invalid("sauvegarde invalide : manifest.json absent"))?.read_to_string(&mut m)?;
    if serde_json::from_str::<serde_json::Value>(&m)?.get("app").and_then(|v| v.as_str()) != Some("ai-note") {
        return Err(AppError::invalid("ce zip n'est pas une sauvegarde ai-note"));
    }
    let mut magic = [0u8; 15];
    ar.by_name(DB_ENTRY)
        .map_err(|_| AppError::invalid("sauvegarde invalide : base absente"))?
        .read_exact(&mut magic)
        .map_err(|_| AppError::invalid("sauvegarde invalide : base illisible"))?;
    if &magic != b"SQLite format 3" {
        return Err(AppError::invalid("sauvegarde invalide : base illisible"));
    }
    fs::copy(zip_path, pending(paths))?;
    Ok(())
}

/// Appele au demarrage AVANT l'ouverture de la base. Retourne true si une restauration a ete installee.
pub fn apply_pending_restore(paths: &AppPaths) -> bool {
    let (pend, appl) = (pending(paths), applying(paths));
    if !pend.exists() {
        return false;
    }
    let run = || -> AppResult<()> {
        let mut ar = zip::ZipArchive::new(fs::File::open(&pend)?).map_err(zerr)?;
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        fs::create_dir_all(&paths.backups)?;
        // Ancienne base mise de cote (jamais supprimee), fichiers -wal/-shm compris.
        for ext in ["", "-wal", "-shm"] {
            let from = PathBuf::from(format!("{}{ext}", paths.db_file.to_string_lossy()));
            if from.exists() {
                fs::rename(&from, paths.backups.join(format!("prerestore-{stamp}.db{ext}")))?;
            }
        }
        let mut out = fs::File::create(&paths.db_file)?;
        std::io::copy(&mut ar.by_name(DB_ENTRY).map_err(zerr)?, &mut out)?;
        Ok(())
    };
    match run() {
        Ok(()) => {
            let _ = fs::rename(&pend, &appl);
            tracing::info!("restore: database installed");
            true
        }
        Err(e) => {
            tracing::error!("restore failed: {e}");
            let _ = fs::rename(&pend, paths.root.join("restore-failed.zip"));
            false
        }
    }
}

/// Base ouverte : extrait l'audio du zip dans le dossier audio courant et corrige les chemins.
pub async fn finish_restore(state: &AppState) -> AppResult<()> {
    let appl = applying(&state.paths);
    if !appl.exists() {
        return Ok(());
    }
    let dir = state.audio_dir();
    fs::create_dir_all(&dir)?;
    let (a, d) = (appl.clone(), dir.clone());
    tokio::task::spawn_blocking(move || -> AppResult<()> {
        let mut ar = zip::ZipArchive::new(fs::File::open(a)?).map_err(zerr)?;
        for i in 0..ar.len() {
            let mut f = ar.by_index(i).map_err(zerr)?;
            // Uniquement le nom de fichier : pas de traversee de dossiers depuis le zip.
            let Some(name) = f.name().map_err(zerr)?.strip_prefix("audio/").and_then(|n| Path::new(n).file_name().map(|x| x.to_owned())) else { continue };
            std::io::copy(&mut f, &mut fs::File::create(d.join(name))?)?;
        }
        Ok(())
    })
    .await
    .map_err(|e| AppError::Other(e.to_string()))??;
    // Les chemins de la base peuvent venir d'un autre poste : on pointe vers les fichiers presents.
    let rows: Vec<(String, String)> = sqlx::query_as("SELECT note_id, path FROM audio_files").fetch_all(&state.db).await?;
    for (id, p) in rows {
        if crate::services::audio_library::resolve(&p, &dir).exists() {
            continue;
        }
        if let Some(name) = Path::new(&p).file_name() {
            let cand = dir.join(name);
            if cand.exists() {
                sqlx::query("UPDATE audio_files SET path = ? WHERE note_id = ?").bind(cand.to_string_lossy().into_owned()).bind(id).execute(&state.db).await?;
            }
        }
    }
    let _ = fs::remove_file(appl);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_rejects_foreign_zip_and_apply_swaps_db() {
        let root = std::env::temp_dir().join(format!("ai-note-bk-{}", crate::db::new_id()));
        let paths = AppPaths::from_root(root.clone(), root.join("logs"));
        paths.create_all().unwrap();

        let mk = |name: &str, manifest: &str, db: &[u8]| {
            let p = root.join(name);
            let mut zw = zip::ZipWriter::new(fs::File::create(&p).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            zw.start_file(MANIFEST, o).unwrap();
            zw.write_all(manifest.as_bytes()).unwrap();
            zw.start_file(DB_ENTRY, o).unwrap();
            zw.write_all(db).unwrap();
            zw.finish().unwrap();
            p
        };
        let bad = mk("bad.zip", r#"{"app":"other"}"#, b"SQLite format 3\0xxxx");
        assert!(stage_restore(&paths, &bad).is_err());
        let notdb = mk("notdb.zip", r#"{"app":"ai-note"}"#, b"garbage garbage garbage");
        assert!(stage_restore(&paths, &notdb).is_err());

        let good = mk("good.zip", r#"{"app":"ai-note"}"#, b"SQLite format 3\0new-db-bytes");
        fs::write(&paths.db_file, b"old").unwrap();
        stage_restore(&paths, &good).unwrap();
        assert!(apply_pending_restore(&paths));
        assert!(fs::read(&paths.db_file).unwrap().starts_with(b"SQLite format 3"));
        assert!(applying(&paths).exists() && !pending(&paths).exists());
        assert_eq!(fs::read_dir(&paths.backups).unwrap().count(), 1); // ancienne base conservee
        let _ = fs::remove_dir_all(root);
    }
}
