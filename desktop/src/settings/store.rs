//! Cache memoire + persistance des valeurs non-defaut + diffusion des changements.
use super::{flags, registry};
use crate::db::now;
use crate::error::{AppError, AppResult};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};
use sqlx::{Row, SqlitePool};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use tokio::sync::broadcast;

/// Changement diffuse par `subscribe()`. Pour un flag : `key` = nom du flag, `value` = bool.
#[derive(Debug, Clone, Serialize)]
pub struct Change {
    pub key: String,
    pub value: Value,
    pub is_flag: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct SettingEntry {
    pub key: String,
    pub value: Value,
    pub default: Value,
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct FlagEntry {
    pub key: &'static str,
    pub description: &'static str,
    pub enabled: bool,
    pub default: bool,
}

#[derive(Clone)]
pub struct SettingsStore {
    db: SqlitePool,
    values: Arc<RwLock<HashMap<String, Value>>>, // uniquement les valeurs non-defaut
    flags: Arc<RwLock<HashMap<String, bool>>>,
    tx: broadcast::Sender<Change>,
}

impl SettingsStore {
    pub async fn load(db: SqlitePool) -> AppResult<Self> {
        let mut values = HashMap::new();
        for row in sqlx::query("SELECT key, value FROM settings").fetch_all(&db).await? {
            let key: String = row.get(0);
            let raw: String = row.get(1);
            // Valeur invalide ou cle disparue : ignoree (le defaut s'applique).
            if let (Some(def), Ok(v)) = (registry::find(&key), serde_json::from_str::<Value>(&raw)) {
                if let Ok(v) = def.validate(&v) {
                    values.insert(key, v);
                }
            }
        }
        let mut fl = HashMap::new();
        for row in sqlx::query("SELECT key, enabled FROM feature_flags").fetch_all(&db).await? {
            let key: String = row.get(0);
            if flags::find(&key).is_some() {
                fl.insert(key, row.get::<bool, _>(1));
            }
        }
        let (tx, _) = broadcast::channel(64);
        Ok(Self { db, values: Arc::new(RwLock::new(values)), flags: Arc::new(RwLock::new(fl)), tx })
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Change> {
        self.tx.subscribe()
    }

    pub fn get_value(&self, key: &str) -> Option<Value> {
        let def = registry::find(key)?;
        Some(self.values.read().unwrap().get(key).cloned().unwrap_or_else(|| def.default.clone()))
    }

    /// Lecture typee ; cle inconnue ou type incompatible => valeur `Default` du type.
    pub fn get<T: DeserializeOwned + Default>(&self, key: &str) -> T {
        self.get_value(key).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
    }

    pub async fn set(&self, key: &str, value: Value) -> AppResult<Value> {
        let def = registry::find(key).ok_or_else(|| AppError::invalid(format!("unknown setting {key}")))?;
        let v = def.validate(&value)?;
        if v == def.default {
            sqlx::query("DELETE FROM settings WHERE key = ?").bind(key).execute(&self.db).await?;
            self.values.write().unwrap().remove(key);
        } else {
            sqlx::query(
                "INSERT INTO settings (key, value, updated_at) VALUES (?, ?, ?)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            )
            .bind(key)
            .bind(v.to_string())
            .bind(now())
            .execute(&self.db)
            .await?;
            self.values.write().unwrap().insert(key.to_string(), v.clone());
        }
        let _ = self.tx.send(Change { key: key.into(), value: v.clone(), is_flag: false });
        Ok(v)
    }

    pub async fn reset(&self, key: &str) -> AppResult<Value> {
        let def = registry::find(key).ok_or_else(|| AppError::invalid(format!("unknown setting {key}")))?;
        self.set(key, def.default.clone()).await
    }

    pub fn all(&self) -> Vec<SettingEntry> {
        let vals = self.values.read().unwrap();
        registry::REGISTRY
            .iter()
            .map(|d| {
                let v = vals.get(d.key);
                SettingEntry {
                    key: d.key.to_string(),
                    value: v.cloned().unwrap_or_else(|| d.default.clone()),
                    default: d.default.clone(),
                    is_default: v.is_none(),
                }
            })
            .collect()
    }

    // ---- flags ----

    pub fn flag(&self, key: &str) -> bool {
        match flags::find(key) {
            Some(f) => self.flags.read().unwrap().get(key).copied().unwrap_or(f.default),
            None => false,
        }
    }

    pub async fn set_flag(&self, key: &str, enabled: bool) -> AppResult<()> {
        let f = flags::find(key).ok_or_else(|| AppError::invalid(format!("unknown flag {key}")))?;
        if enabled == f.default {
            sqlx::query("DELETE FROM feature_flags WHERE key = ?").bind(key).execute(&self.db).await?;
            self.flags.write().unwrap().remove(key);
        } else {
            sqlx::query(
                "INSERT INTO feature_flags (key, enabled, updated_at) VALUES (?, ?, ?)
                 ON CONFLICT(key) DO UPDATE SET enabled = excluded.enabled, updated_at = excluded.updated_at",
            )
            .bind(key)
            .bind(enabled)
            .bind(now())
            .execute(&self.db)
            .await?;
            self.flags.write().unwrap().insert(key.to_string(), enabled);
        }
        let _ = self.tx.send(Change { key: key.into(), value: json!(enabled), is_flag: true });
        Ok(())
    }

    pub async fn reset_flag(&self, key: &str) -> AppResult<()> {
        let f = flags::find(key).ok_or_else(|| AppError::invalid(format!("unknown flag {key}")))?;
        self.set_flag(key, f.default).await
    }

    pub fn all_flags(&self) -> Vec<FlagEntry> {
        flags::FLAGS
            .iter()
            .map(|f| FlagEntry { key: f.key, description: f.description, enabled: self.flag(f.key), default: f.default })
            .collect()
    }

    // ---- export / import (F-SET-06) : jamais de secrets (ils vivent dans le coffre) ----

    pub fn export(&self) -> Value {
        // Etat machine (dates d'envoi/sauvegarde, onboarding) non exporte.
        const SKIP: [&str; 3] = ["digest.last_sent_date", "backup.last_db_backup", "widget.position"];
        let settings: serde_json::Map<String, Value> = self
            .all()
            .into_iter()
            .filter(|e| !e.is_default && !SKIP.contains(&e.key.as_str()))
            .map(|e| (e.key, e.value))
            .collect();
        let flags: serde_json::Map<String, Value> =
            self.all_flags().into_iter().filter(|f| f.enabled != f.default).map(|f| (f.key.to_string(), json!(f.enabled))).collect();
        json!({ "app": "ai-note", "version": 1, "settings": settings, "flags": flags })
    }

    /// Retourne (appliques, ignores). Les valeurs invalides ou inconnues sont ignorees.
    pub async fn import(&self, data: &Value) -> AppResult<(usize, usize)> {
        if data.get("app").and_then(Value::as_str) != Some("ai-note") {
            return Err(AppError::invalid("not an ai-note settings file"));
        }
        let (mut ok, mut skipped) = (0, 0);
        if let Some(map) = data.get("settings").and_then(Value::as_object) {
            for (k, v) in map {
                if self.set(k, v.clone()).await.is_ok() { ok += 1 } else { skipped += 1 }
            }
        }
        if let Some(map) = data.get("flags").and_then(Value::as_object) {
            for (k, v) in map {
                match v.as_bool() {
                    Some(b) if self.set_flag(k, b).await.is_ok() => ok += 1,
                    _ => skipped += 1,
                }
            }
        }
        Ok((ok, skipped))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::pool::connect_memory;

    #[tokio::test]
    async fn set_get_persist_only_non_default() {
        let db = connect_memory().await.unwrap();
        let s = SettingsStore::load(db.clone()).await.unwrap();
        assert_eq!(s.get::<i64>("capture.max_duration_min"), 15);
        s.set("capture.max_duration_min", json!(20)).await.unwrap();
        assert_eq!(s.get::<i64>("capture.max_duration_min"), 20);
        assert!(s.set("capture.max_duration_min", json!(0)).await.is_err());
        assert!(s.set("nope", json!(1)).await.is_err());
        // reload depuis la DB
        let s2 = SettingsStore::load(db.clone()).await.unwrap();
        assert_eq!(s2.get::<i64>("capture.max_duration_min"), 20);
        // retour au defaut => ligne supprimee
        s.set("capture.max_duration_min", json!(15)).await.unwrap();
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM settings").fetch_one(&db).await.unwrap();
        assert_eq!(n, 0);
    }

    #[tokio::test]
    async fn broadcast_flags_export_import() {
        let db = connect_memory().await.unwrap();
        let s = SettingsStore::load(db).await.unwrap();
        let mut rx = s.subscribe();
        s.set("app.theme", json!("dark")).await.unwrap();
        assert_eq!(rx.recv().await.unwrap().key, "app.theme");
        assert!(s.flag("tasks.auto_accept"));
        s.set_flag("tasks.auto_accept", false).await.unwrap();
        assert!(!s.flag("tasks.auto_accept"));
        let exp = s.export();
        s.reset("app.theme").await.unwrap();
        s.reset_flag("tasks.auto_accept").await.unwrap();
        let (ok, skipped) = s.import(&exp).await.unwrap();
        assert_eq!((ok, skipped), (2, 0));
        assert_eq!(s.get::<String>("app.theme"), "dark");
        assert!(s.import(&json!({"app": "x"})).await.is_err());
    }
}
