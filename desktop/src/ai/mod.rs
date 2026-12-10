//! Couche IA generique (PRD 9.1). Aucun nom de fournisseur ici ni dans la logique metier (L-08) :
//! le pipeline ne connait que `SttProvider` / `LlmProvider` et les profils `ai_profiles`.
pub mod adapters;
pub mod commands;
pub mod pipeline;
pub mod chunking;
pub mod registry;
pub mod schema;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Segment {
    pub start_ms: i64,
    pub end_ms: i64,
    pub text: String,
}

/// Sortie STT normalisee (PRD 9.4).
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Transcript {
    pub text: String,
    pub language: Option<String>,
    pub segments: Vec<Segment>,
}

pub struct SttRequest {
    /// Fichier FLAC complet.
    pub audio: Vec<u8>,
    /// `None` = detection automatique.
    pub language: Option<String>,
    /// Dictionnaire personnel (F-AI-14), si l'adaptateur le gere.
    pub prompt: Option<String>,
}

pub struct LlmRequest {
    pub system: String,
    pub user: String,
}

#[derive(Debug, thiserror::Error)]
pub enum AiError {
    /// Connexion, DNS ou delai depasse : hors-ligne, ne consomme pas de tentative (F-AI-06).
    #[error("network: {0}")]
    Network(String),
    #[error("HTTP {status}: {msg}")]
    Http { status: u16, msg: String },
    /// Reponse inexploitable (JSON invalide, schema non respecte).
    #[error("invalid response: {0}")]
    Invalid(String),
    #[error("config: {0}")]
    Config(String),
}

impl AiError {
    pub fn is_offline(&self) -> bool {
        matches!(self, AiError::Network(_))
    }
}

#[async_trait]
pub trait SttProvider: Send + Sync {
    async fn transcribe(&self, req: SttRequest) -> Result<Transcript, AiError>;
}

#[async_trait]
pub trait LlmProvider: Send + Sync {
    /// Retourne un objet JSON (non valide par rapport au schema metier : voir `schema.rs`).
    async fn complete_json(&self, req: LlmRequest, schema: &Value) -> Result<Value, AiError>;
}

/// HTTPS obligatoire, sauf localhost / 127.0.0.1 (Ollama, LM Studio).
pub fn check_url(url: &str) -> Result<(), String> {
    let u = reqwest::Url::parse(url).map_err(|_| "invalid URL".to_string())?;
    match u.scheme() {
        "https" => Ok(()),
        "http" if matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]")) => Ok(()),
        _ => Err("HTTPS required (http only allowed for localhost)".into()),
    }
}

pub(crate) fn client(timeout_s: u64) -> Result<reqwest::Client, AiError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_s))
        .build()
        .map_err(|e| AiError::Config(e.to_string()))
}

pub(crate) fn net_err(e: reqwest::Error) -> AiError {
    if e.is_connect() || e.is_timeout() || e.is_request() {
        AiError::Network(e.without_url().to_string())
    } else {
        AiError::Invalid(e.without_url().to_string())
    }
}

/// Lit le corps d'une reponse ; erreur HTTP => `AiError::Http` (corps tronque, jamais loggue).
pub(crate) async fn read_json(resp: reqwest::Response) -> Result<Value, AiError> {
    let status = resp.status();
    let body = resp.text().await.map_err(net_err)?;
    if !status.is_success() {
        let msg: String = body.chars().take(200).collect();
        return Err(AiError::Http { status: status.as_u16(), msg });
    }
    serde_json::from_str(&body).map_err(|e| AiError::Invalid(format!("body is not JSON: {e}")))
}

/// Extrait un objet JSON d'un texte de modele (clotures ```json, texte autour).
pub fn parse_json_lenient(text: &str) -> Result<Value, AiError> {
    let t = text.trim();
    if let Ok(v) = serde_json::from_str::<Value>(t) {
        return Ok(v);
    }
    let (a, b) = (t.find('{'), t.rfind('}'));
    if let (Some(a), Some(b)) = (a, b) {
        if a < b {
            if let Ok(v) = serde_json::from_str::<Value>(&t[a..=b]) {
                return Ok(v);
            }
        }
    }
    Err(AiError::Invalid("model output is not valid JSON".into()))
}

/// Consignes JSON ajoutees au prompt systeme quand le mode JSON natif n'est pas utilise.
pub(crate) fn json_instructions(schema: &Value) -> String {
    format!("\n\nRespond with a single JSON object only, no prose, no markdown fences. It must follow this JSON schema:\n{schema}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_only_except_localhost() {
        assert!(check_url("https://router.huggingface.co/v1").is_ok());
        assert!(check_url("http://localhost:11434/v1").is_ok());
        assert!(check_url("http://127.0.0.1:1234").is_ok());
        assert!(check_url("http://example.com").is_err());
        assert!(check_url("ftp://localhost").is_err());
    }

    #[test]
    fn lenient_json() {
        assert_eq!(parse_json_lenient("```json\n{\"a\":1}\n```").unwrap()["a"], 1);
        assert_eq!(parse_json_lenient("Voici: {\"a\":2} fin").unwrap()["a"], 2);
        assert!(parse_json_lenient("pas de json").is_err());
    }
}
