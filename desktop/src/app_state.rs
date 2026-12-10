use crate::cli::Cli;
use crate::error::{AppError, AppResult};
use crate::settings::SettingsStore;
use sqlx::SqlitePool;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;

/// Dossiers de donnees (PRD 8.3). `--data-dir` remplace la racine.
#[derive(Debug, Clone)]
pub struct AppPaths {
    pub root: PathBuf,
    pub data: PathBuf,
    pub db_file: PathBuf,
    pub backups: PathBuf,
    /// Dossier audio par defaut ; voir `AppState::audio_dir` pour la valeur effective.
    pub audio: PathBuf,
    pub prompts: PathBuf,
    pub logs: PathBuf,
}

impl AppPaths {
    pub fn resolve(cli: &Cli) -> Self {
        let env_dir = |var: &str| {
            std::env::var_os(var).map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("ai-note")
        };
        let (root, logs) = match &cli.data_dir {
            Some(d) => (d.clone(), d.join("logs")),
            None => (env_dir("APPDATA"), env_dir("LOCALAPPDATA").join("logs")),
        };
        Self::from_root(root, logs)
    }

    pub fn from_root(root: PathBuf, logs: PathBuf) -> Self {
        let data = root.join("data");
        Self {
            db_file: data.join("ai-note.db"),
            backups: root.join("backups"),
            audio: root.join("audio"),
            prompts: root.join("prompts"),
            data,
            logs,
            root,
        }
    }

    pub fn create_all(&self) -> std::io::Result<()> {
        for d in [&self.data, &self.backups, &self.audio, &self.prompts, &self.logs] {
            std::fs::create_dir_all(d)?;
        }
        Ok(())
    }
}

/// Chemins choisis par l'utilisateur dans un dialogue natif ouvert cote Rust (S3).
/// Les commandes qui lisent ou ecrivent hors du dossier de donnees n'acceptent que ces chemins, une seule fois :
/// le webview ne peut donc pas fournir un chemin arbitraire.
#[derive(Default)]
pub struct PickedPaths(Mutex<HashSet<PathBuf>>);

impl PickedPaths {
    pub fn grant(&self, path: PathBuf) {
        self.0.lock().unwrap().insert(path);
    }

    /// Retire `path` des chemins autorises et le retourne ; erreur s'il ne vient pas d'un dialogue.
    pub fn consume(&self, path: &str) -> AppResult<PathBuf> {
        let p = PathBuf::from(path);
        if self.0.lock().unwrap().remove(&p) { Ok(p) } else { Err(AppError::invalid("chemin non choisi dans un dialogue")) }
    }
}

/// Etat gere par Tauri. Les autres chantiers ajoutent leurs champs ici (recorder, etc.).
pub struct AppState {
    pub picked: PickedPaths,
    pub db: SqlitePool,
    pub settings: SettingsStore,
    pub paths: AppPaths,
    pub cli: Cli,
    /// Reveille le worker de jobs apres l'insertion d'un job.
    pub job_notify: Arc<Notify>,
    /// Enregistreur vocal (chantier capture).
    pub recorder: crate::audio::recorder::Recorder,
}

impl AppState {
    /// Dossier audio effectif : `audio.dir` si defini, sinon le defaut.
    pub fn audio_dir(&self) -> PathBuf {
        let s: String = self.settings.get("audio.dir");
        if s.trim().is_empty() { self.paths.audio.clone() } else { Path::new(&s).to_path_buf() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picked_path_is_single_use() {
        let p = PickedPaths::default();
        assert!(p.consume("C:/x.zip").is_err());
        p.grant(PathBuf::from("C:/x.zip"));
        assert_eq!(p.consume("C:/x.zip").unwrap(), PathBuf::from("C:/x.zip"));
        assert!(p.consume("C:/x.zip").is_err());
    }
}
