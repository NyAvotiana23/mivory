//! Anthropic Messages API : `POST {base_url|https://api.anthropic.com}/v1/messages`.
use crate::ai::registry::Profile;
use crate::ai::{client, json_instructions, net_err, parse_json_lenient, read_json, AiError, LlmProvider, LlmRequest};
use async_trait::async_trait;
use serde_json::{json, Value};

pub struct Anthropic {
    url: String,
    key: Option<String>,
    model: String,
    timeout_s: u64,
    temperature: Option<f64>,
    max_tokens: u64,
}

impl Anthropic {
    pub fn new(p: &Profile, key: Option<String>) -> Result<Self, AiError> {
        let base = p.base_url.clone().filter(|b| !b.is_empty()).unwrap_or_else(|| "https://api.anthropic.com".into());
        crate::ai::check_url(&base).map_err(AiError::Config)?;
        Ok(Self {
            url: format!("{}/v1/messages", base.trim_end_matches('/')),
            key,
            model: p.model.clone(),
            timeout_s: p.param_u64("timeout_s", 60),
            temperature: p.param_f64("temperature"),
            max_tokens: p.param_u64("max_tokens", 2000),
        })
    }
}

#[async_trait]
impl LlmProvider for Anthropic {
    async fn complete_json(&self, req: LlmRequest, schema: &Value) -> Result<Value, AiError> {
        let mut body = json!({"model": self.model, "max_tokens": self.max_tokens,
            "system": format!("{}{}", req.system, json_instructions(schema)),
            "messages": [{"role": "user", "content": req.user}]});
        if let Some(t) = self.temperature { body["temperature"] = json!(t); }
        let mut r = client(self.timeout_s)?.post(&self.url).header("anthropic-version", "2023-06-01");
        if let Some(k) = &self.key { r = r.header("x-api-key", k); }
        let v = read_json(r.json(&body).send().await.map_err(net_err)?).await?;
        let text = v["content"].as_array().and_then(|a| a.iter().find_map(|b| b.get("text")?.as_str())).ok_or_else(|| AiError::Invalid("missing text block".into()))?;
        parse_json_lenient(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::types::Json;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn messages_api() {
        let srv = MockServer::start().await;
        Mock::given(method("POST")).and(path("/v1/messages")).and(header("x-api-key", "k")).and(header("anthropic-version", "2023-06-01"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"content": [{"type": "text", "text": "{\"title\": \"t\"}"}]})))
            .mount(&srv).await;
        let p = Profile { id: "a".into(), step: "llm".into(), kind: "anthropic".into(), base_url: Some(srv.uri()), model: "claude-sonnet-5-5".into(),
            secret_ref: None, params: Json(json!({})), fallback_profile_id: None };
        let a = Anthropic::new(&p, Some("k".into())).unwrap();
        assert_eq!(a.complete_json(LlmRequest { system: "s".into(), user: "u".into() }, &json!({})).await.unwrap()["title"], "t");
    }
}
