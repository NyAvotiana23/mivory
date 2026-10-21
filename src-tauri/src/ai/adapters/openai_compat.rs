//! API compatible OpenAI : chat (`/chat/completions`) et STT (`/audio/transcriptions`).
//! Couvre OpenAI, Groq, Mistral, OpenRouter, Ollama, LM Studio, HF router...
use crate::ai::registry::Profile;
use crate::ai::{chunking, client, json_instructions, net_err, parse_json_lenient, read_json, AiError, LlmProvider, LlmRequest, Segment, SttProvider, SttRequest, Transcript};
use async_trait::async_trait;
use serde_json::{json, Value};

fn base(p: &Profile) -> Result<String, AiError> {
    let b = p.base_url.clone().filter(|b| !b.is_empty()).ok_or_else(|| AiError::Config("base_url required".into()))?;
    crate::ai::check_url(&b).map_err(AiError::Config)?;
    Ok(b.trim_end_matches('/').to_string())
}

pub struct OpenAiChat {
    url: String,
    key: Option<String>,
    model: String,
    timeout_s: u64,
    temperature: Option<f64>,
    max_tokens: Option<u64>,
    json_mode: bool,
}

impl OpenAiChat {
    pub fn new(p: &Profile, key: Option<String>) -> Result<Self, AiError> {
        Ok(Self {
            url: format!("{}/chat/completions", base(p)?),
            key,
            model: p.model.clone(),
            timeout_s: p.param_u64("timeout_s", 60),
            temperature: p.param_f64("temperature"),
            max_tokens: p.params.get("max_tokens").and_then(Value::as_u64),
            json_mode: p.param_bool("json_mode", false),
        })
    }
}

#[async_trait]
impl LlmProvider for OpenAiChat {
    async fn complete_json(&self, req: LlmRequest, schema: &Value) -> Result<Value, AiError> {
        // Mode JSON natif : response_format ; dans tous les cas les consignes de schema sont ajoutees au prompt (PRD 9.1).
        let system = format!("{}{}", req.system, json_instructions(schema));
        let mut body = json!({"model": self.model, "messages": [
            {"role": "system", "content": system}, {"role": "user", "content": req.user}]});
        if let Some(t) = self.temperature { body["temperature"] = json!(t); }
        if let Some(m) = self.max_tokens { body["max_tokens"] = json!(m); }
        if self.json_mode { body["response_format"] = json!({"type": "json_object"}); }
        let mut r = client(self.timeout_s)?.post(&self.url);
        if let Some(k) = &self.key { r = r.bearer_auth(k); }
        let v = read_json(r.json(&body).send().await.map_err(net_err)?).await?;
        let text = v["choices"][0]["message"]["content"].as_str().ok_or_else(|| AiError::Invalid("missing message content".into()))?;
        parse_json_lenient(text)
    }
}

pub struct OpenAiStt {
    url: String,
    key: Option<String>,
    model: String,
    timeout_s: u64,
    forced_lang: Option<String>,
    chunk_30s: bool,
}

impl OpenAiStt {
    pub fn new(p: &Profile, key: Option<String>) -> Result<Self, AiError> {
        let lang = p.params.get("language").and_then(Value::as_str).filter(|l| !l.is_empty() && *l != "auto");
        Ok(Self {
            url: format!("{}/audio/transcriptions", base(p)?),
            key,
            model: p.model.clone(),
            timeout_s: p.param_u64("timeout_s", 120),
            forced_lang: lang.map(String::from),
            chunk_30s: p.param_bool("chunk_30s", false),
        })
    }

    async fn one(&self, audio: Vec<u8>, lang: Option<&str>, prompt: Option<&str>) -> Result<Transcript, AiError> {
        let file = reqwest::multipart::Part::bytes(audio).file_name("audio.flac").mime_str("audio/flac").map_err(|e| AiError::Config(e.to_string()))?;
        let mut form = reqwest::multipart::Form::new().part("file", file).text("model", self.model.clone()).text("response_format", "verbose_json");
        if let Some(l) = lang { form = form.text("language", l.to_string()); }
        if let Some(p) = prompt.filter(|p| !p.is_empty()) { form = form.text("prompt", p.to_string()); }
        let mut r = client(self.timeout_s)?.post(&self.url);
        if let Some(k) = &self.key { r = r.bearer_auth(k); }
        let v = read_json(r.multipart(form).send().await.map_err(net_err)?).await?;
        parse(&v, lang)
    }
}

/// Whisper renvoie parfois le nom de la langue ("french") plutot que le code.
fn lang_code(l: &str) -> String {
    match l.to_lowercase().as_str() {
        "french" => "fr".into(),
        "english" => "en".into(),
        "malagasy" => "mg".into(),
        other => other.to_string(),
    }
}

fn parse(v: &Value, forced: Option<&str>) -> Result<Transcript, AiError> {
    let text = v.get("text").and_then(Value::as_str).ok_or_else(|| AiError::Invalid("missing 'text'".into()))?;
    let ms = |k: &str, s: &Value| s.get(k).and_then(Value::as_f64).map(|x| (x * 1000.0) as i64);
    let segments = v.get("segments").and_then(Value::as_array).map(|a| {
        a.iter().filter_map(|s| Some(Segment { start_ms: ms("start", s)?, end_ms: ms("end", s)?, text: s.get("text")?.as_str()?.trim().to_string() })).collect()
    }).unwrap_or_default();
    let language = v.get("language").and_then(Value::as_str).map(lang_code).or_else(|| forced.map(String::from));
    Ok(Transcript { text: text.trim().to_string(), language, segments })
}

#[async_trait]
impl SttProvider for OpenAiStt {
    async fn transcribe(&self, req: SttRequest) -> Result<Transcript, AiError> {
        let lang = req.language.clone().or_else(|| self.forced_lang.clone());
        chunking::run_chunked(req.audio, self.chunk_30s, |b| self.one(b, lang.as_deref(), req.prompt.as_deref())).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::types::Json;
    use wiremock::matchers::{body_partial_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn profile(step: &str, kind: &str, base: &str, params: Value) -> Profile {
        Profile { id: "t".into(), step: step.into(), kind: kind.into(), base_url: Some(base.into()), model: "m1".into(), secret_ref: None,
            params: Json(params), fallback_profile_id: None }
    }

    #[tokio::test]
    async fn chat_json_mode() {
        let srv = MockServer::start().await;
        Mock::given(method("POST")).and(path("/chat/completions")).and(header("authorization", "Bearer k"))
            .and(body_partial_json(json!({"model": "m1", "response_format": {"type": "json_object"}, "temperature": 0.2})))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"choices": [{"message": {"content": "```json\n{\"ok\": true}\n```"}}]})))
            .mount(&srv).await;
        let a = OpenAiChat::new(&profile("llm", "openai_compatible_chat", &srv.uri(), json!({"json_mode": true, "temperature": 0.2})), Some("k".into())).unwrap();
        let v = a.complete_json(LlmRequest { system: "s".into(), user: "u".into() }, &json!({})).await.unwrap();
        assert_eq!(v["ok"], true);
    }

    #[tokio::test]
    async fn chat_without_json_mode_has_no_response_format() {
        let srv = MockServer::start().await;
        Mock::given(method("POST")).and(path("/chat/completions"))
            .respond_with(|r: &wiremock::Request| {
                let b: Value = serde_json::from_slice(&r.body).unwrap();
                assert!(b.get("response_format").is_none());
                assert!(b["messages"][0]["content"].as_str().unwrap().contains("JSON schema"));
                ResponseTemplate::new(200).set_body_json(json!({"choices": [{"message": {"content": "{\"a\":1}"}}]}))
            })
            .mount(&srv).await;
        let a = OpenAiChat::new(&profile("llm", "openai_compatible_chat", &srv.uri(), json!({})), None).unwrap();
        assert_eq!(a.complete_json(LlmRequest { system: "s".into(), user: "u".into() }, &json!({"type":"object"})).await.unwrap()["a"], 1);
    }

    #[tokio::test]
    async fn stt_verbose_json() {
        let srv = MockServer::start().await;
        Mock::given(method("POST")).and(path("/audio/transcriptions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"text": "Bonjour", "language": "french", "segments": [{"start": 0.0, "end": 1.5, "text": " Bonjour"}]})))
            .mount(&srv).await;
        let a = OpenAiStt::new(&profile("stt", "openai_compatible_stt", &srv.uri(), json!({})), None).unwrap();
        let t = a.transcribe(SttRequest { audio: vec![1], language: None, prompt: Some("Rakoto".into()) }).await.unwrap();
        assert_eq!((t.text.as_str(), t.language.as_deref(), t.segments[0].end_ms), ("Bonjour", Some("fr"), 1500));
    }

    #[test]
    fn rejects_plain_http_remote() {
        assert!(OpenAiChat::new(&profile("llm", "openai_compatible_chat", "http://example.com/v1", json!({})), None).is_err());
    }
}
