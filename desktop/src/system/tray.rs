//! Icone de zone de notification (F-CORE-03, F-REC-03).
use super::windows;
use crate::app_state::AppState;
use crate::i18n::{self, Msg};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

pub struct TrayHandles {
    tray: TrayIcon,
    /// Entrees a libelle fixe, avec leur texte : permet de changer de langue sans recreer le menu.
    items: Vec<(MenuItem<Wry>, Msg)>,
    voice_item: MenuItem<Wry>,
    recording: AtomicBool,
    last_secs: AtomicU64,
}

fn icon(recording: bool) -> Image<'static> {
    let bytes: &[u8] = if recording {
        include_bytes!("../../icons/tray-rec.png")
    } else {
        include_bytes!("../../icons/tray.png")
    };
    Image::from_bytes(bytes).expect("embedded tray icon is a valid png")
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let en = i18n::is_en(&app.state::<AppState>());
    let item = |id: &str, m: Msg| MenuItem::with_id(app, id, i18n::text(en, m), true, None::<&str>);
    let open = item("open", Msg::TrayOpen)?;
    let voice = item("voice", Msg::TrayVoiceStart)?;
    let text = item("text", Msg::TrayText)?;
    let widget = item("widget", Msg::TrayWidget)?;
    let settings = item("settings", Msg::TraySettings)?;
    let quit = item("quit", Msg::TrayQuit)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &sep1, &voice, &text, &widget, &sep2, &settings, &quit])?;

    let tray = TrayIconBuilder::with_id("main")
        .icon(icon(false))
        .tooltip("ai-note")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => windows::open_main(app, None),
            "voice" => windows::toggle_recording(app),
            "text" => windows::open_quick_note(app),
            "widget" => windows::toggle_widget(app),
            "settings" => windows::open_main(app, Some("/settings")),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::DoubleClick { .. } = event {
                windows::open_main(tray.app_handle(), None);
            }
        })
        .build(app)?;

    let items = vec![(open, Msg::TrayOpen), (text, Msg::TrayText), (widget, Msg::TrayWidget), (settings, Msg::TraySettings), (quit, Msg::TrayQuit)];
    app.manage(TrayHandles { tray, items, voice_item: voice, recording: AtomicBool::new(false), last_secs: AtomicU64::new(u64::MAX) });
    Ok(())
}

fn voice_label(recording: bool) -> Msg {
    if recording { Msg::TrayVoiceStop } else { Msg::TrayVoiceStart }
}

/// A appeler quand `app.ui_language` change : retraduit le menu et l'info-bulle.
pub fn refresh_labels(app: &AppHandle) {
    let Some(h) = app.try_state::<TrayHandles>() else { return };
    let en = i18n::is_en(&app.state::<AppState>());
    for (item, msg) in &h.items {
        let _ = item.set_text(i18n::text(en, *msg));
    }
    let _ = h.voice_item.set_text(i18n::text(en, voice_label(h.recording.load(Ordering::Relaxed))));
    h.last_secs.store(u64::MAX, Ordering::Relaxed); // l'info-bulle se retraduit au prochain tick
}

/// Bascule l'icone rouge et l'info-bulle « Enregistrement en cours — 00:42 » (F-REC-03).
/// Peut etre appelee a 10 Hz : les mises a jour systeme ne se font qu'au changement.
pub fn set_tray_recording(app: &AppHandle, recording: bool, elapsed_ms: u64) {
    let Some(h) = app.try_state::<TrayHandles>() else { return };
    if h.recording.swap(recording, Ordering::Relaxed) != recording {
        let _ = h.tray.set_icon(Some(icon(recording)));
        let _ = h.voice_item.set_text(i18n::text(i18n::is_en(&app.state::<AppState>()), voice_label(recording)));
        h.last_secs.store(u64::MAX, Ordering::Relaxed);
    }
    let secs = if recording { elapsed_ms / 1000 } else { u64::MAX - 1 };
    if h.last_secs.swap(secs, Ordering::Relaxed) != secs {
        let tip = if recording { tooltip(i18n::is_en(&app.state::<AppState>()), elapsed_ms) } else { "ai-note".to_string() };
        let _ = h.tray.set_tooltip(Some(tip));
    }
}

pub fn tooltip(en: bool, elapsed_ms: u64) -> String {
    let s = elapsed_ms / 1000;
    format!("{} — {:02}:{:02}", i18n::text(en, Msg::TrayRecording), s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    #[test]
    fn tooltip_format() {
        assert_eq!(super::tooltip(false, 42_900), "Enregistrement en cours — 00:42");
        assert_eq!(super::tooltip(true, 754_000), "Recording — 12:34");
    }
}
