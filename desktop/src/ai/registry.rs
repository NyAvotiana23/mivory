//! Profil (table `ai_profiles`) -> adaptateur. Ajouter un adaptateur = un fichier + un bras de `match` ici.
use super::adapters::{anthropic::Anthropic, hf_asr::HfAsr, local_whisper::LocalWhisper, openai_compat::{OpenAiChat, OpenAiStt}};
use super::{check_url, AiError, LlmProvider, SttProvider};
use crate::error::{AppError, AppResult};
use crate::secrets;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::types::Json;
use sqlx::SqlitePool;

pub const STT_KINDS: [&str; 3] = ["hf_asr", "openai_compatible_stt", "local_whisper"];
pub const LLM_KINDS: [&str; 2] = ["openai_compatible_chat", "anthropic"];

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Profile {
    pub id: String,
    pub step: String,
    pub kind: String,
    pub base_url: Option<String>,
    pub model: String,
    pub secret_ref: Option<String>,
    pub params: Json<Value>,
    pub fallback_profile_id: Option<String>,
}

impl Profile {
    pub fn param_u64(&self, k: &str, default: u64) -> u64 {
        self.params.get(k).and_then(Value::as_u64).unwrap_or(default)
    }
    pub fn param_bool(&self, k: &str, default: bool) -> bool {
        self.params.get(k).and_then(Value::as_bool).unwrap_or(default)
    }
    pub fn param_f64(&self, k: &str) -> Option<f64> {
        self.params.get(k).and_then(Value::as_f64)
    }
    /// Cle API lue dans le Gestionnaire d'identifiants (jamais loggee). `None` si le profil n'en demande pas.
    pub fn secret(&self) -> Result<Option<String>, AiError> {
        match self.secret_ref.as_deref().filter(|s| !s.is_empty()) {
            None => Ok(None),
            Some(r) => match secrets::get(r) {
                Ok(Some(v)) if !v.is_empty() => Ok(Some(v)),
                Ok(_) => Err(AiError::Config(format!("API key '{r}' is not configured"))),
                Err(e) => Err(AiError::Config(e.to_string())),
            },
        }
    }
}

pub async fn list(db: &SqlitePool) -> AppResult<Vec<Profile>> {
    Ok(sqlx::query_as("SELECT * FROM ai_profiles ORDER BY step, id").fetch_all(db).await?)
}

pub async fn get(db: &SqlitePool, id: &str) -> AppResult<Profile> {
    sqlx::query_as("SELECT * FROM ai_profiles WHERE id = ?")
        .bind(id)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| AppError::not_found(format!("ai profile {id}")))
}

/// Verifie un profil avant ecriture.
pub fn validate(p: &Profile) -> AppResult<()> {
    let kinds: &[&str] = match p.step.as_str() {
        "stt" => &STT_KINDS,
        "llm" => &LLM_KINDS,
        _ => return Err(AppError::invalid("step must be stt or llm")),
    };
    if !kinds.contains(&p.kind.as_str()) {
        return Err(AppError::invalid(format!("kind {} not valid for step {}", p.kind, p.step)));
    }
    if p.model.trim().is_empty() {
        return Err(AppError::invalid("model required"));
    }
    if !p.params.is_object() {
        return Err(AppError::invalid("params must be an object"));
    }
    if let Some(u) = p.base_url.as_deref().filter(|u| !u.is_empty()) {
        check_url(u).map_err(AppError::invalid)?;
    }
    if let Some(r) = p.secret_ref.as_deref().filter(|r| !r.is_empty()) {
        if !secrets::valid_key(r) {
            return Err(AppError::invalid("bad secret_ref"));
        }
    }
    Ok(())
}

pub fn build_stt(p: &Profile) -> Result<Box<dyn SttProvider>, AiError> {
    if p.step != "stt" {
        return Err(AiError::Config(format!("profile {} is not an stt profile", p.id)));
    }
    match p.kind.as_str() {
        "hf_asr" => Ok(Box::new(HfAsr::new(p, p.secret()?)?)),
        "openai_compatible_stt" => Ok(Box::new(OpenAiStt::new(p, p.secret()?)?)),
        "local_whisper" => Ok(Box::new(LocalWhisper::new(p))),
        k => Err(AiError::Config(format!("unknown stt kind {k}"))),
    }
}

pub fn build_llm(p: &Profile) -> Result<Box<dyn LlmProvider>, AiError> {
    if p.step != "llm" {
        return Err(AiError::Config(format!("profile {} is not an llm profile", p.id)));
    }
    match p.kind.as_str() {
        "openai_compatible_chat" => Ok(Box::new(OpenAiChat::new(p, p.secret()?)?)),
        "anthropic" => Ok(Box::new(Anthropic::new(p, p.secret()?)?)),
        k => Err(AiError::Config(format!("unknown llm kind {k}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::pool::connect_memory;

    #[tokio::test]
    async fn seeded_profiles_load_and_validate() {
        let db = connect_memory().await.unwrap();
        let all = list(&db).await.unwrap();
        assert_eq!(all.len(), 4);
        for p in &all {
            validate(p).unwrap();
        }
        let mut bad = get(&db, "llm-default").await.unwrap();
        bad.base_url = Some("http://evil.example.com".into());
        assert!(validate(&bad).is_err());
        bad.base_url = None;
        bad.kind = "hf_asr".into();
        assert!(validate(&bad).is_err());
    }
}
