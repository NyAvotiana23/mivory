//! STT Hugging Face Inference : `POST {base_url}/{model}`, corps = audio FLAC brut.
//! Le dictionnaire personnel n'est pas injecte ici : l'API ASR HF n'expose pas de prompt initial
//! (`generate_kwargs.prompt_ids` indisponible) ; il l'est pour les adaptateurs qui le permettent.
use crate::ai::registry::Profile;
use crate::ai::{chunking, client, net_err, read_json, AiError, Segment, SttProvider, SttRequest, Transcript};
use async_trait::async_trait;
use serde_json::Value;

pub struct HfAsr {
    url: String,
    key: Option<String>,
    timeout_s: u64,
    return_timestamps: bool,
    forced_lang: Option<String>,
    chunk_30s: bool,
}

pub const DEFAULT_BASE: &str = "https://router.huggingface.co/hf-inference/models";

impl HfAsr {
    pub fn new(p: &Profile, key: Option<String>) -> Result<Self, AiError> {
        let base = p.base_url.clone().filter(|b| !b.is_empty()).unwrap_or_else(|| DEFAULT_BASE.into());
        crate::ai::check_url(&base).map_err(AiError::Config)?;
        let lang = p.params.get("language").and_then(Value::as_str).filter(|l| !l.is_empty() && *l != "auto");
        Ok(Self {
            url: format!("{}/{}", base.trim_end_matches('/'), p.model),
            key,
            timeout_s: p.param_u64("timeout_s", 120),
            return_timestamps: p.param_bool("return_timestamps", true),
            forced_lang: lang.map(String::from),
            chunk_30s: p.param_bool("chunk_30s", true),
        })
    }

    async fn one(&self, audio: Vec<u8>, lang: Option<&str>) -> Result<Transcript, AiError> {
        let mut req = client(self.timeout_s)?.post(&self.url).header("Content-Type", "audio/flac");
        if let Some(k) = &self.key {
            req = req.bearer_auth(k);
        }
        let mut query: Vec<(&str, String)> = vec![];
        if self.return_timestamps {
            query.push(("return_timestamps", "true".into()));
        }
        if let Some(l) = lang {
            query.push(("language", l.into()));
        }
        let v = read_json(req.query(&query).body(audio).send().await.map_err(net_err)?).await?;
        parse(&v, lang)
    }
}

/// `{text, chunks:[{text, timestamp:[s,e]}]}` -> sortie normalisee.
fn parse(v: &Value, forced: Option<&str>) -> Result<Transcript, AiError> {
    let text = v.get("text").and_then(Value::as_str).ok_or_else(|| AiError::Invalid("missing 'text'".into()))?;
    let ms = |x: Option<&Value>| x.and_then(Value::as_f64).map(|s| (s * 1000.0) as i64);
    let segments = v
        .get("chunks")
        .and_then(Value::as_array)
        .map(|cs| {
            cs.iter()
                .filter_map(|c| {
                    let t = c.get("timestamp")?.as_array()?;
                    let start = ms(t.first())?;
                    // Le dernier segment peut avoir une fin nulle.
                    let end = ms(t.get(1)).unwrap_or(start);
                    Some(Segment { start_ms: start, end_ms: end, text: c.get("text")?.as_str()?.trim().to_string() })
                })
                .collect()
        })
        .unwrap_or_default();
    // Langue : celle renvoyee si presente, sinon la langue forcee, sinon inconnue (le LLM peut la deduire).
    let language = v.get("language").and_then(Value::as_str).map(String::from).or_else(|| forced.map(String::from));
    Ok(Transcript { text: text.trim().to_string(), language, segments })
}

#[async_trait]
impl SttProvider for HfAsr {
    async fn transcribe(&self, req: SttRequest) -> Result<Transcript, AiError> {
        let lang = req.language.clone().or_else(|| self.forced_lang.clone());
        chunking::run_chunked(req.audio, self.chunk_30s, |bytes| self.one(bytes, lang.as_deref())).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use sqlx::types::Json;
    use wiremock::matchers::{header, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    pub fn profile(base: &str, params: Value) -> Profile {
        Profile { id: "t".into(), step: "stt".into(), kind: "hf_asr".into(), base_url: Some(base.into()), model: "openai/whisper-large-v3".into(),
            secret_ref: None, params: Json(params), fallback_profile_id: None }
    }

    #[tokio::test]
    async fn transcribes_and_normalizes() {
        let srv = MockServer::start().await;
        Mock::given(method("POST")).and(path("/openai/whisper-large-v3")).and(header("authorization", "Bearer k")).and(header("content-type", "audio/flac"))
            .and(query_param("language", "mg"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"text": " Salama ", "chunks": [{"text": " Salama ", "timestamp": [0.0, 2.4]}]})))
            .mount(&srv).await;
        let a = HfAsr::new(&profile(&srv.uri(), json!({"language": "mg"})), Some("k".into())).unwrap();
        let t = a.transcribe(SttRequest { audio: vec![1, 2, 3], language: None, prompt: None }).await.unwrap();
        assert_eq!(t, Transcript { text: "Salama".into(), language: Some("mg".into()), segments: vec![Segment { start_ms: 0, end_ms: 2400, text: "Salama".into() }] });
    }

    #[tokio::test]
    async fn http_error_and_offline() {
        let srv = MockServer::start().await;
        Mock::given(method("POST")).respond_with(ResponseTemplate::new(503).set_body_string("loading")).mount(&srv).await;
        let a = HfAsr::new(&profile(&srv.uri(), json!({})), None).unwrap();
        let e = a.transcribe(SttRequest { audio: vec![1], language: None, prompt: None }).await.unwrap_err();
        assert!(matches!(e, AiError::Http { status: 503, .. }) && !e.is_offline());
        // port ferme : hors-ligne
        let dead = HfAsr::new(&profile("http://127.0.0.1:9", json!({})), None).unwrap();
        let e = dead.transcribe(SttRequest { audio: vec![1], language: None, prompt: None }).await.unwrap_err();
        assert!(e.is_offline(), "{e}");
    }
}
