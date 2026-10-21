//! Envoi SMTP (lettre). Le mot de passe vient du coffre Windows (`smtp_password`) et n'est jamais loggue.
use crate::app_state::AppState;
use crate::error::{AppError, AppResult};
use crate::secrets;
use lettre::message::{Mailbox, MultiPart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use std::time::Duration;

pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    /// starttls | tls | none
    pub security: String,
    pub username: String,
    pub from: String,
    pub password: String,
}

impl SmtpConfig {
    pub fn load(state: &AppState) -> AppResult<Self> {
        let s = &state.settings;
        let username: String = s.get("smtp.username");
        let from: String = s.get("smtp.from");
        let host: String = s.get("smtp.host");
        if host.trim().is_empty() || username.trim().is_empty() {
            return Err(AppError::invalid("SMTP non configure (serveur ou adresse manquants)"));
        }
        let password = secrets::get("smtp_password")?.unwrap_or_default();
        Ok(Self {
            host,
            port: s.get::<u16>("smtp.port"),
            security: s.get("smtp.security"),
            from: if from.trim().is_empty() { username.clone() } else { from },
            username,
            password,
        })
    }
}

fn smtp_err(e: impl std::fmt::Display) -> AppError {
    AppError::Other(format!("smtp: {e}"))
}

pub async fn send(cfg: &SmtpConfig, to: &str, subject: &str, html: &str, text: &str) -> AppResult<()> {
    let from: Mailbox = cfg.from.parse().map_err(|_| AppError::invalid("adresse expediteur invalide"))?;
    let to: Mailbox = to.parse().map_err(|_| AppError::invalid("adresse destinataire invalide"))?;
    let msg = Message::builder()
        .from(from)
        .to(to)
        .subject(subject)
        .multipart(MultiPart::alternative_plain_html(text.to_string(), html.to_string()))
        .map_err(smtp_err)?;

    let builder = match cfg.security.as_str() {
        "tls" => AsyncSmtpTransport::<Tokio1Executor>::relay(&cfg.host).map_err(smtp_err)?,
        "none" => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&cfg.host),
        _ => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&cfg.host).map_err(smtp_err)?,
    };
    let mut builder = builder.port(cfg.port).timeout(Some(Duration::from_secs(30)));
    if !cfg.password.is_empty() {
        builder = builder.credentials(Credentials::new(cfg.username.clone(), cfg.password.clone()));
    }
    builder.build().send(msg).await.map_err(smtp_err)?;
    Ok(())
}
