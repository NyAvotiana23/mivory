//! Planificateur : boucle tokio toutes les 30 s (pas de crate cron).
//! Recapitulatif quotidien (+ rattrapage), sauvegarde quotidienne, espace disque, integrite audio.
use crate::app_state::AppState;
use crate::i18n::{self, Msg};
use crate::notify;
use crate::{audio_library, backup, digest, tasks};
use chrono::{Duration as CDuration, Local, NaiveDateTime, NaiveTime};
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// Decision d'envoi du recapitulatif (F-NOTIF-03/05, L-11) :
/// - jamais deux fois le meme jour ;
/// - pas avant `digest_time` ;
/// - au demarrage (rattrapage) seulement avant `catchup_until` ;
/// - application deja lancee : dans les 10 min apres l'heure prevue (ou avant `catchup_until`).
pub fn should_send(now: NaiveDateTime, last_sent: &str, digest_time: NaiveTime, catchup_until: NaiveTime, at_startup: bool) -> bool {
    if last_sent == now.date().format("%Y-%m-%d").to_string() {
        return false;
    }
    let t = now.time();
    if t < digest_time {
        return false;
    }
    if at_startup {
        return t < catchup_until;
    }
    t < catchup_until || t.signed_duration_since(digest_time) < CDuration::minutes(10)
}

fn time(state: &AppState, key: &str) -> NaiveTime {
    NaiveTime::parse_from_str(&state.settings.get::<String>(key), "%H:%M").unwrap_or_default()
}

/// Delai avant l'echeance a partir duquel le rappel est affiche (F-NOTIF-01).
const DUE_REMINDER_LEAD_MIN: i64 = 60;

pub fn spawn(app: AppHandle) {
    tauri::async_runtime::spawn(run(app));
}

async fn run(app: AppHandle) {
    let state = app.state::<AppState>();
    if let Err(e) = backup::finish_restore(&state).await {
        tracing::error!("restore (audio) failed: {e}");
    }
    // Verification d'integrite en tache separee : le hachage de tous les fichiers peut etre long.
    if !state.cli.safe_mode && state.settings.flag("audio.integrity_check_on_start") {
        let app2 = app.clone();
        tauri::async_runtime::spawn(async move {
            let state = app2.state::<AppState>();
            let issues = audio_library::integrity_check(&state.db, &state.audio_dir()).await.unwrap_or_default();
            if !issues.is_empty() {
                tracing::warn!("audio integrity: {} problem(s)", issues.len());
                notify::toast(&app2, "ai-note", &i18n::text_n(i18n::is_en(&state), Msg::AudioIntegrity, issues.len()));
            }
        });
    }

    let mut tick = tokio::time::interval(Duration::from_secs(30));
    let mut startup = true;
    let mut gave_up_on = String::new(); // jour ou les 3 tentatives ont echoue
    let mut ticks = 0u64;
    let mut disk_warned = false;
    loop {
        tick.tick().await;

        // ponytail: les retries dorment dans la boucle (le tick suivant attend) ; a deplacer dans une tache si ca gene.
        let now = Local::now().naive_local();
        let today = now.date().format("%Y-%m-%d").to_string();
        let smtp_ready = !state.settings.get::<String>("smtp.username").trim().is_empty();
        if state.settings.flag("digest.enabled")
            && smtp_ready
            && gave_up_on != today
            && should_send(now, &state.settings.get::<String>("digest.last_sent_date"), time(&state, "digest.time"), time(&state, "digest.catchup_until"), startup)
        {
            if send_with_retries(&state).await {
                let _ = state.settings.set("digest.last_sent_date", serde_json::json!(today)).await;
            } else {
                gave_up_on = today;
                notify::toast(&app, "ai-note", i18n::text(i18n::is_en(&state), Msg::DigestFailed));
            }
        }
        startup = false;

        // F-NOTIF-01 : rappel des taches dont l'echeance (date + heure) tombe dans l'heure. Un rappel par echeance.
        match tasks::take_due_reminders(&state.db, Local::now().naive_local(), DUE_REMINDER_LEAD_MIN).await {
            Ok(n) if n > 0 => notify::toast(&app, "ai-note", &i18n::text_n(i18n::is_en(&state), Msg::DueSoon, n)),
            Ok(_) => {}
            Err(e) => tracing::warn!("due reminders failed: {e}"),
        }

        // Toutes les heures (et au premier tick) : sauvegarde du jour et espace disque (F-AUD-07).
        if ticks % 120 == 0 {
            if let Err(e) = backup::daily_db_backup(&state).await {
                tracing::warn!("daily db backup failed: {e}");
            }
            let gb: u64 = state.settings.get::<i64>("audio.low_disk_threshold_gb").max(0) as u64;
            let low = gb > 0 && audio_library::free_space(&state.audio_dir()).is_some_and(|f| f < gb * 1024 * 1024 * 1024);
            if low && !disk_warned {
                notify::toast(&app, "ai-note", &i18n::text_n(i18n::is_en(&state), Msg::LowDisk, gb));
            }
            disk_warned = low;
        }
        ticks += 1;
    }
}

/// 3 tentatives espacees d'une minute, chacune journalisee par `digest::send`.
async fn send_with_retries(state: &AppState) -> bool {
    for attempt in 1..=3 {
        match digest::send(state, false).await {
            Ok(_) => return true,
            Err(e) => {
                tracing::warn!("digest attempt {attempt}/3 failed: {e}");
                if attempt < 3 {
                    tokio::time::sleep(Duration::from_secs(60)).await;
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(h: u32, m: u32) -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 10, 21).unwrap().and_hms_opt(h, m, 0).unwrap()
    }
    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    #[test]
    fn once_per_day_and_not_before_time() {
        assert!(!should_send(at(6, 59), "", t(7, 0), t(12, 0), false));
        assert!(should_send(at(7, 0), "", t(7, 0), t(12, 0), false));
        assert!(!should_send(at(7, 0), "2026-10-21", t(7, 0), t(12, 0), false));
        assert!(should_send(at(7, 0), "2026-10-20", t(7, 0), t(12, 0), false));
    }

    #[test]
    fn catch_up_only_before_cutoff() {
        assert!(should_send(at(9, 30), "", t(7, 0), t(12, 0), true));
        assert!(!should_send(at(12, 0), "", t(7, 0), t(12, 0), true));
        assert!(!should_send(at(15, 0), "", t(7, 0), t(12, 0), true));
        // deja lance : fenetre de 10 min si l'heure est apres le seuil
        assert!(should_send(at(18, 5), "", t(18, 0), t(12, 0), false));
        assert!(!should_send(at(18, 30), "", t(18, 0), t(12, 0), false));
    }
}
