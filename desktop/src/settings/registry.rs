//! Declaration de tous les parametres (PRD 9.3 + cles des autres chantiers).
//! Le schema est exporte au frontend (`settings_schema`).
use crate::error::{AppError, AppResult};
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::LazyLock;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Kind {
    Bool,
    Int { min: i64, max: i64 },
    Float { min: f64, max: f64 },
    Str,
    Enum { values: Vec<&'static str> },
    /// Combinaison modificateurs + une touche (L-09), ex. `Ctrl+Alt+N`.
    Hotkey,
    /// `HH:MM`
    Time,
    Email,
    /// Liste de chaines ; `allowed` vide = libre.
    StrList { allowed: Vec<&'static str> },
    Object,
}

#[derive(Debug, Clone, Serialize)]
pub struct SettingDef {
    pub key: &'static str,
    pub category: &'static str,
    pub kind: Kind,
    pub default: Value,
}

fn d(key: &'static str, category: &'static str, kind: Kind, default: Value) -> SettingDef {
    SettingDef { key, category, kind, default }
}

pub const DIGEST_SECTIONS: [&str; 7] =
    ["overdue", "today", "upcoming", "ai_created", "notes_yesterday", "errors", "stats"];

pub static REGISTRY: LazyLock<Vec<SettingDef>> = LazyLock::new(|| {
    use Kind::*;
    vec![
        // Capture et raccourcis
        d("hotkey.voice_toggle", "capture", Hotkey, json!("Ctrl+Alt+N")),
        d("hotkey.text_note", "capture", Hotkey, json!("Ctrl+Alt+T")),
        d("hotkey.toggle_widget", "capture", Hotkey, json!("Ctrl+Alt+W")),
        d("hotkey.open_app", "capture", Hotkey, json!("Ctrl+Alt+P")),
        d("capture.max_duration_min", "capture", Int { min: 1, max: 120 }, json!(15)),
        d("capture.reset_project_after_note", "capture", Bool, json!(false)),
        d("capture.sounds", "capture", Bool, json!(true)),
        d("capture.forced_language", "capture", Enum { values: vec!["auto", "fr", "mg", "en"] }, json!("auto")),
        d("capture.auto_expand_widget", "capture", Bool, json!(true)),
        d("capture.mic_device", "capture", Str, json!("")),
        // Widget
        d("widget.position", "widget", Object, json!({})),
        d("widget.opacity", "widget", Float { min: 0.3, max: 1.0 }, json!(1.0)),
        d("widget.visible", "widget", Bool, json!(true)),
        d("widget.expanded", "widget", Bool, json!(false)),
        // "" = projet par defaut
        d("widget.selected_project_id", "widget", Str, json!("")),
        // IA
        d("ai.stt_profile", "ai", Str, json!("stt-whisper-local")),
        d("ai.llm_profile", "ai", Str, json!("llm-default")),
        // Profil STT par langue forcee : {"mg": "stt-mg"} (PRD 9.1)
        d("ai.stt_profile_by_lang", "ai", Object, json!({})),
        d("ai.analysis_language", "ai", Enum { values: vec!["fr", "en", "mg", "same_as_note"] }, json!("fr")),
        // Audio ("" = dossier par defaut %APPDATA%\ai-note\audio)
        d("audio.dir", "audio", Str, json!("")),
        d("audio.low_disk_threshold_gb", "audio", Int { min: 0, max: 10_000 }, json!(2)),
        // Notifications / recapitulatif
        d("digest.time", "notifications", Time, json!("07:00")),
        d("digest.recipient", "notifications", Email, json!("")),
        d("digest.sections", "notifications", StrList { allowed: DIGEST_SECTIONS.to_vec() }, json!(DIGEST_SECTIONS)),
        d("digest.skip_if_empty", "notifications", Bool, json!(true)),
        d("digest.projects", "notifications", StrList { allowed: vec![] }, json!([])),
        d("digest.catchup_until", "notifications", Time, json!("12:00")),
        d("digest.last_sent_date", "notifications", Str, json!("")),
        d("notifications.dnd_enabled", "notifications", Bool, json!(false)),
        d("notifications.dnd_start", "notifications", Time, json!("22:00")),
        d("notifications.dnd_end", "notifications", Time, json!("07:00")),
        d("smtp.host", "notifications", Str, json!("smtp.gmail.com")),
        d("smtp.port", "notifications", Int { min: 1, max: 65535 }, json!(587)),
        d("smtp.security", "notifications", Enum { values: vec!["starttls", "tls", "none"] }, json!("starttls")),
        d("smtp.username", "notifications", Str, json!("")),
        d("smtp.from", "notifications", Str, json!("")),
        // General
        d("app.autostart", "general", Bool, json!(true)),
        d("app.ui_language", "general", Enum { values: vec!["fr", "en"] }, json!("fr")),
        d("app.theme", "general", Enum { values: vec!["system", "light", "dark"] }, json!("system")),
        d("onboarding.done", "general", Bool, json!(false)),
        // Acces des assistants IA (serveur MCP local) ; lu au demarrage.
        d("mcp.enabled", "advanced", Bool, json!(false)),
        d("mcp.port", "advanced", Int { min: 1024, max: 65535 }, json!(7878)),
        // Donnees
        d("backup.last_db_backup", "data", Str, json!("")),
    ]
});

pub fn find(key: &str) -> Option<&'static SettingDef> {
    REGISTRY.iter().find(|d| d.key == key)
}

/// Raccourci valide : au moins un modificateur + exactement une touche (L-09).
fn valid_hotkey(s: &str) -> bool {
    const MODS: [&str; 5] = ["Ctrl", "Alt", "Shift", "Super", "Meta"];
    let parts: Vec<&str> = s.split('+').map(str::trim).collect();
    if parts.len() < 2 || parts.iter().any(|p| p.is_empty()) {
        return false;
    }
    let (key, mods) = parts.split_last().unwrap();
    !MODS.contains(key) && mods.iter().all(|m| MODS.contains(m))
}

fn valid_time(s: &str) -> bool {
    chrono::NaiveTime::parse_from_str(s, "%H:%M").is_ok() && s.len() == 5
}

impl SettingDef {
    /// Valide et normalise une valeur.
    pub fn validate(&self, v: &Value) -> AppResult<Value> {
        let bad = |m: &str| AppError::invalid(format!("{}: {}", self.key, m));
        match &self.kind {
            Kind::Bool => v.as_bool().map(Value::from).ok_or_else(|| bad("bool expected")),
            Kind::Int { min, max } => {
                let n = v.as_i64().ok_or_else(|| bad("integer expected"))?;
                if n < *min || n > *max {
                    return Err(bad(&format!("must be in {min}..={max}")));
                }
                Ok(json!(n))
            }
            Kind::Float { min, max } => {
                let n = v.as_f64().ok_or_else(|| bad("number expected"))?;
                if n < *min || n > *max {
                    return Err(bad(&format!("must be in {min}..={max}")));
                }
                Ok(json!(n))
            }
            Kind::Str => v.as_str().map(|s| json!(s)).ok_or_else(|| bad("string expected")),
            Kind::Enum { values } => match v.as_str() {
                Some(s) if values.contains(&s) => Ok(json!(s)),
                _ => Err(bad(&format!("must be one of {values:?}"))),
            },
            Kind::Hotkey => match v.as_str() {
                Some(s) if valid_hotkey(s) => Ok(json!(s.split('+').map(str::trim).collect::<Vec<_>>().join("+"))),
                _ => Err(bad("modifier(s) + one key expected, e.g. Ctrl+Alt+N")),
            },
            Kind::Time => match v.as_str() {
                Some(s) if valid_time(s) => Ok(json!(s)),
                _ => Err(bad("HH:MM expected")),
            },
            Kind::Email => match v.as_str() {
                Some("") => Ok(json!("")),
                Some(s) if s.contains('@') && !s.contains(' ') => Ok(json!(s)),
                _ => Err(bad("e-mail address expected")),
            },
            Kind::StrList { allowed } => {
                let arr = v.as_array().ok_or_else(|| bad("array expected"))?;
                let mut out = Vec::new();
                for item in arr {
                    let s = item.as_str().ok_or_else(|| bad("array of strings expected"))?;
                    if !allowed.is_empty() && !allowed.contains(&s) {
                        return Err(bad(&format!("unknown value {s}")));
                    }
                    out.push(json!(s));
                }
                Ok(Value::Array(out))
            }
            Kind::Object => {
                if v.is_object() {
                    Ok(v.clone())
                } else {
                    Err(bad("object expected"))
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(k: &str) -> &'static SettingDef {
        find(k).unwrap()
    }

    #[test]
    fn defaults_are_valid_and_keys_unique() {
        let mut seen = std::collections::HashSet::new();
        for d in REGISTRY.iter() {
            assert!(seen.insert(d.key), "duplicate {}", d.key);
            assert!(d.validate(&d.default).is_ok(), "default invalid: {}", d.key);
        }
    }

    #[test]
    fn validation_rules() {
        assert!(def("capture.max_duration_min").validate(&json!(0)).is_err());
        assert!(def("capture.max_duration_min").validate(&json!(30)).is_ok());
        assert!(def("widget.opacity").validate(&json!(0.1)).is_err());
        assert!(def("app.theme").validate(&json!("blue")).is_err());
        assert!(def("digest.time").validate(&json!("7:00")).is_err());
        assert!(def("digest.time").validate(&json!("07:30")).is_ok());
        assert!(def("hotkey.voice_toggle").validate(&json!("N")).is_err());
        assert!(def("hotkey.voice_toggle").validate(&json!("Ctrl+Alt")).is_err());
        assert!(def("hotkey.voice_toggle").validate(&json!("Ctrl + Shift+F5")).is_ok());
        assert!(def("digest.sections").validate(&json!(["nope"])).is_err());
    }
}
