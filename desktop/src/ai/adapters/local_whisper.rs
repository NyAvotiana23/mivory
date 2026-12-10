//! STT local : faster-whisper lance en sous-processus Python (`scripts/whisper_transcribe.py`, embarque).
//! Aucun reseau : une erreur ici n'est jamais « hors-ligne », le profil de secours prend le relais.
//! Prerequis machine : Python 3 + `pip install faster-whisper`. Le modele (`small`, `medium`…) est telecharge
//! par faster-whisper au premier usage.
use crate::ai::registry::Profile;
use crate::ai::{AiError, Segment, SttProvider, SttRequest, Transcript};
use async_trait::async_trait;
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

const SCRIPT: &str = include_str!("../../../scripts/whisper_transcribe.py");

pub struct LocalWhisper {
    python: String,
    model: String,
    device: String,
    compute_type: String,
    forced_lang: Option<String>,
    timeout_s: u64,
}

#[derive(Deserialize)]
struct Out {
    text: String,
    language: Option<String>,
    #[serde(default)]
    segments: Vec<Segment>,
}

impl LocalWhisper {
    pub fn new(p: &Profile) -> Self {
        let s = |k: &str, d: &str| p.params.get(k).and_then(Value::as_str).filter(|v| !v.is_empty()).unwrap_or(d).to_string();
        let lang = s("language", "auto");
        Self {
            python: s("python", "python"),
            model: p.model.clone(),
            device: s("device", "cpu"),
            compute_type: s("compute_type", "int8"),
            forced_lang: (lang != "auto").then_some(lang),
            timeout_s: p.param_u64("timeout_s", 600),
        }
    }
}

/// Fichier temporaire supprime a la sortie (meme en cas d'erreur).
struct TempFile(std::path::PathBuf);
impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn parse(stdout: &[u8]) -> Result<Transcript, AiError> {
    let o: Out = serde_json::from_slice(stdout).map_err(|e| AiError::Invalid(format!("whisper output: {e}")))?;
    Ok(Transcript { text: o.text.trim().to_string(), language: o.language, segments: o.segments })
}

#[async_trait]
impl SttProvider for LocalWhisper {
    // ponytail: un processus (et un chargement de modele) par note ; serveur Python persistant si la latence gene.
    async fn transcribe(&self, req: SttRequest) -> Result<Transcript, AiError> {
        let id = crate::db::new_id();
        let dir = std::env::temp_dir();
        let script = TempFile(dir.join(format!("ai-note-whisper-{id}.py")));
        let audio = TempFile(dir.join(format!("ai-note-whisper-{id}.flac")));
        let io = |e: std::io::Error| AiError::Config(format!("temp file: {}", e.kind()));
        tokio::fs::write(&script.0, SCRIPT).await.map_err(io)?;
        tokio::fs::write(&audio.0, &req.audio).await.map_err(io)?;

        let lang = req.language.or_else(|| self.forced_lang.clone()).unwrap_or_else(|| "auto".into());
        let mut cmd = tokio::process::Command::new(&self.python);
        cmd.arg(&script.0).arg(&audio.0).args([&self.model, &self.device, &self.compute_type, &lang])
            .arg(req.prompt.unwrap_or_default())
            .env("PYTHONIOENCODING", "utf-8")
            .kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW : pas de console qui clignote.

        let out = tokio::time::timeout(Duration::from_secs(self.timeout_s), cmd.output())
            .await
            .map_err(|_| AiError::Invalid(format!("whisper timed out after {} s", self.timeout_s)))?
            .map_err(|e| AiError::Config(format!("cannot run '{}': {} (install Python 3 and faster-whisper)", self.python, e.kind())))?;
        if !out.status.success() {
            // Derniere ligne de stderr seulement (trace Python), jamais le texte transcrit (L-07).
            let err = String::from_utf8_lossy(&out.stderr);
            let last = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(200).collect::<String>();
            return Err(AiError::Config(format!("whisper failed: {last}")));
        }
        parse(&out.stdout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_script_output() {
        let t = parse(br#"{"text":" Bonjour ","language":"fr","segments":[{"start_ms":0,"end_ms":1200,"text":"Bonjour"}]}"#).unwrap();
        assert_eq!(t, Transcript { text: "Bonjour".into(), language: Some("fr".into()), segments: vec![Segment { start_ms: 0, end_ms: 1200, text: "Bonjour".into() }] });
        assert!(parse(b"Traceback").is_err());
    }

    #[tokio::test]
    async fn missing_python_is_config_error_not_offline() {
        let p = Profile { id: "t".into(), step: "stt".into(), kind: "local_whisper".into(), base_url: None, model: "small".into(), secret_ref: None,
            params: sqlx::types::Json(serde_json::json!({"python": "python-does-not-exist-xyz"})), fallback_profile_id: None };
        let e = LocalWhisper::new(&p).transcribe(SttRequest { audio: vec![1], language: None, prompt: None }).await.unwrap_err();
        assert!(matches!(e, AiError::Config(_)) && !e.is_offline(), "{e}");
    }
}
