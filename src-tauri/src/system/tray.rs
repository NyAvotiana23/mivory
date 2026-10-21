//! Icone de zone de notification (F-CORE-03, F-REC-03).
use super::windows;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

pub struct TrayHandles {
    tray: TrayIcon,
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
    let open = MenuItem::with_id(app, "open", "Ouvrir ai-note", true, None::<&str>)?;
    let voice = MenuItem::with_id(app, "voice", "Démarrer une note vocale", true, None::<&str>)?;
    let text = MenuItem::with_id(app, "text", "Nouvelle note texte", true, None::<&str>)?;
    let widget = MenuItem::with_id(app, "widget", "Afficher/Masquer le widget", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Paramètres", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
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

    app.manage(TrayHandles { tray, voice_item: voice, recording: AtomicBool::new(false), last_secs: AtomicU64::new(u64::MAX) });
    Ok(())
}

/// Bascule l'icone rouge et l'info-bulle « Enregistrement en cours — 00:42 » (F-REC-03).
/// Peut etre appelee a 10 Hz : les mises a jour systeme ne se font qu'au changement.
pub fn set_tray_recording(app: &AppHandle, recording: bool, elapsed_ms: u64) {
    let Some(h) = app.try_state::<TrayHandles>() else { return };
    if h.recording.swap(recording, Ordering::Relaxed) != recording {
        let _ = h.tray.set_icon(Some(icon(recording)));
        let _ = h.voice_item.set_text(if recording { "Arrêter la note vocale" } else { "Démarrer une note vocale" });
        h.last_secs.store(u64::MAX, Ordering::Relaxed);
    }
    let secs = if recording { elapsed_ms / 1000 } else { u64::MAX - 1 };
    if h.last_secs.swap(secs, Ordering::Relaxed) != secs {
        let tip = if recording { tooltip(elapsed_ms) } else { "ai-note".to_string() };
        let _ = h.tray.set_tooltip(Some(tip));
    }
}

pub fn tooltip(elapsed_ms: u64) -> String {
    let s = elapsed_ms / 1000;
    format!("Enregistrement en cours — {:02}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    #[test]
    fn tooltip_format() {
        assert_eq!(super::tooltip(42_900), "Enregistrement en cours — 00:42");
        assert_eq!(super::tooltip(754_000), "Enregistrement en cours — 12:34");
    }
}
