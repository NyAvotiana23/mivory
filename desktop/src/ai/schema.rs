//! Contrat de sortie du LLM (PRD 9.4) : schema JSON, validation, et appel avec un nouvel essai.
use super::{AiError, LlmProvider, LlmRequest};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::LazyLock;

pub static ANALYSIS_SCHEMA: LazyLock<Value> = LazyLock::new(|| {
    let nullable = |t: &str| json!({"type": [t, "null"]});
    json!({
        "type": "object",
        "required": ["title", "summary", "tasks"],
        "properties": {
            "title": {"type": "string"},
            "summary": {"type": "string"},
            "category": {"type": ["string", "null"]},
            "language": {"enum": ["fr", "mg", "en", "mixed", null]},
            "topics": {"type": "array", "items": {"type": "string"}},
            "open_questions": {"type": "array", "items": {"type": "string"}},
            "tasks": {"type": "array", "items": {
                "type": "object",
                "required": ["title"],
                "properties": {
                    "title": {"type": "string", "minLength": 1},
                    "description": nullable("string"),
                    "priority": {"type": ["integer", "null"], "minimum": 1, "maximum": 4},
                    // Pas de `pattern` : une date invalide est ignoree par `valid_date` plutot que de rejeter toute l'analyse.
                    "due_date": {"type": ["string", "null"], "description": "YYYY-MM-DD"},
                    "planned_date": {"type": ["string", "null"], "description": "YYYY-MM-DD"},
                    "estimate_min": {"type": ["integer", "null"], "minimum": 0},
                    "duplicate_of_task_id": nullable("string"),
                    "reasoning": nullable("string")
                }
            }}
        }
    })
});

#[derive(Debug, Clone, Deserialize)]
pub struct AiTask {
    pub title: String,
    pub description: Option<String>,
    pub priority: Option<i64>,
    pub due_date: Option<String>,
    pub planned_date: Option<String>,
    pub estimate_min: Option<i64>,
    pub duplicate_of_task_id: Option<String>,
    pub reasoning: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Analysis {
    pub title: String,
    pub summary: String,
    pub category: Option<String>,
    pub language: Option<String>,
    #[serde(default)]
    pub topics: Vec<String>,
    #[serde(default)]
    pub open_questions: Vec<String>,
    pub tasks: Vec<AiTask>,
}

/// Valide `v` contre le schema ; retourne un message d'erreur utilisable dans le prompt de relance.
pub fn validate(v: &Value) -> Result<Analysis, String> {
    jsonschema::validate(&ANALYSIS_SCHEMA, v).map_err(|e| e.to_string())?;
    serde_json::from_value(v.clone()).map_err(|e| e.to_string())
}

/// Appelle le LLM et valide. JSON invalide : un seul nouvel essai avec le message d'erreur (PRD 9.4).
/// Retourne l'analyse et le JSON brut.
pub async fn complete_analysis(llm: &dyn LlmProvider, req: LlmRequest) -> Result<(Analysis, Value), AiError> {
    let user = req.user.clone();
    let mut last = String::new();
    for attempt in 0..2 {
        let user = if attempt == 0 {
            user.clone()
        } else {
            format!("{user}\n\nYour previous answer was rejected: {last}\nReturn a corrected JSON object only.")
        };
        match llm.complete_json(LlmRequest { system: req.system.clone(), user }, &ANALYSIS_SCHEMA).await {
            Ok(v) => match validate(&v) {
                Ok(a) => return Ok((a, v)),
                Err(e) => last = e,
            },
            Err(AiError::Invalid(e)) => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(AiError::Invalid(format!("model output rejected twice: {last}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use std::sync::Mutex;

    struct Scripted(Mutex<Vec<Result<Value, AiError>>>, Mutex<Vec<String>>);
    #[async_trait]
    impl LlmProvider for Scripted {
        async fn complete_json(&self, req: LlmRequest, _: &Value) -> Result<Value, AiError> {
            self.1.lock().unwrap().push(req.user);
            self.0.lock().unwrap().remove(0)
        }
    }
    fn req() -> LlmRequest {
        LlmRequest { system: "s".into(), user: "note".into() }
    }
    fn good() -> Value {
        json!({"title": "t", "summary": "s", "tasks": [{"title": "x", "priority": 2, "due_date": "2026-10-23"}]})
    }

    #[test]
    fn validation() {
        assert_eq!(validate(&good()).unwrap().tasks.len(), 1);
        assert!(validate(&json!({"title": "t"})).is_err());
        assert!(validate(&json!({"title": "t", "summary": "", "tasks": [{"title": "x", "due_date": "demain"}]})).is_ok(), "bad date dropped later by valid_date");
        assert!(validate(&json!({"title": "t", "summary": "", "tasks": [{"title": "x", "priority": 9}]})).is_err());
        assert!(validate(&json!({"title": "t", "summary": "", "tasks": [{"title": "x", "due_date": null, "planned_date": null}]})).is_ok());
    }

    #[tokio::test]
    async fn retries_once_with_validation_error() {
        let llm = Scripted(Mutex::new(vec![Ok(json!({"title": "t"})), Ok(good())]), Mutex::new(vec![]));
        let (a, _) = complete_analysis(&llm, req()).await.unwrap();
        assert_eq!(a.title, "t");
        let calls = llm.1.lock().unwrap();
        assert_eq!(calls.len(), 2);
        assert!(calls[1].contains("previous answer was rejected") && calls[1].contains("summary"));
    }

    #[tokio::test]
    async fn gives_up_after_second_invalid_and_does_not_retry_network() {
        let llm = Scripted(Mutex::new(vec![Err(AiError::Invalid("not json".into())), Ok(json!({}))]), Mutex::new(vec![]));
        assert!(matches!(complete_analysis(&llm, req()).await, Err(AiError::Invalid(_))));
        let llm = Scripted(Mutex::new(vec![Err(AiError::Network("down".into()))]), Mutex::new(vec![]));
        assert!(complete_analysis(&llm, req()).await.unwrap_err().is_offline());
        assert_eq!(llm.1.lock().unwrap().len(), 1);
    }
}
