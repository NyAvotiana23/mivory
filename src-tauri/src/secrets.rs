//! Secrets dans le Gestionnaire d'identifiants Windows (service `ai-note`).
//! Les valeurs ne sont jamais loggees ni renvoyees au frontend.
use crate::error::{AppError, AppResult};

const SERVICE: &str = "ai-note";

fn entry(key: &str) -> AppResult<keyring::Entry> {
    keyring::Entry::new(SERVICE, key).map_err(|e| AppError::Other(format!("keyring: {e}")))
}

pub fn get(key: &str) -> AppResult<Option<String>> {
    match entry(key)?.get_password() {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(AppError::Other(format!("keyring: {e}"))),
    }
}

pub fn set(key: &str, value: &str) -> AppResult<()> {
    entry(key)?
        .set_password(value)
        .map_err(|e| AppError::Other(format!("keyring: {e}")))
}

pub fn delete(key: &str) -> AppResult<()> {
    match entry(key)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(AppError::Other(format!("keyring: {e}"))),
    }
}

pub fn has(key: &str) -> AppResult<bool> {
    Ok(get(key)?.is_some_and(|v| !v.is_empty()))
}

/// Cles autorisees depuis le frontend (pas de lecture de la valeur).
pub fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 64
        && key.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))
}
