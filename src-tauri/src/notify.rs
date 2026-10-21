//! Toast Windows commun (F-NOTIF-09) : respecte le flag `notifications.toasts` et la plage "Ne pas deranger".
use crate::app_state::AppState;
use chrono::NaiveTime;
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

/// `now` dans la plage [start, end) ; la plage peut passer minuit (22:00 -> 07:00). start == end : jamais.
pub fn in_dnd_window(now: NaiveTime, start: NaiveTime, end: NaiveTime) -> bool {
    if start == end {
        false
    } else if start < end {
        now >= start && now < end
    } else {
        now >= start || now < end
    }
}

fn parse(s: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(s, "%H:%M").ok()
}

/// Affiche un toast sauf si les toasts sont coupes ou si on est dans la plage DND. Jamais de contenu de note (L-07).
pub fn toast(app: &AppHandle, title: &str, body: &str) {
    let state = app.state::<AppState>();
    let s = &state.settings;
    if !s.flag("notifications.toasts") {
        return;
    }
    if s.get::<bool>("notifications.dnd_enabled") {
        let start = parse(&s.get::<String>("notifications.dnd_start"));
        let end = parse(&s.get::<String>("notifications.dnd_end"));
        if let (Some(a), Some(b)) = (start, end) {
            if in_dnd_window(chrono::Local::now().time(), a, b) {
                return;
            }
        }
    }
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        tracing::warn!("toast failed: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    #[test]
    fn dnd_ranges() {
        // meme jour
        assert!(in_dnd_window(t(13, 0), t(12, 0), t(14, 0)));
        assert!(!in_dnd_window(t(14, 0), t(12, 0), t(14, 0)));
        // passe minuit
        assert!(in_dnd_window(t(23, 30), t(22, 0), t(7, 0)));
        assert!(in_dnd_window(t(3, 0), t(22, 0), t(7, 0)));
        assert!(!in_dnd_window(t(7, 0), t(22, 0), t(7, 0)));
        assert!(!in_dnd_window(t(12, 0), t(22, 0), t(7, 0)));
        // plage vide
        assert!(!in_dnd_window(t(1, 0), t(8, 0), t(8, 0)));
    }
}
