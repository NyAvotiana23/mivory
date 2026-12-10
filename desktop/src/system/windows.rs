//! Fonctions de fenetres appelees par le tray, les raccourcis et les commandes.
use crate::app_state::AppState;
use serde_json::{json, Value};
use std::time::Duration;
use tauri::{AppHandle, Emitter, LogicalSize, Manager, Monitor, PhysicalPosition, WebviewWindow};

/// Autorise le protocole asset a lire le dossier audio (S1, F-AUD-03) : c'est le seul dossier servi au webview.
pub fn allow_audio_dir(app: &AppHandle, dir: &std::path::Path) {
    if let Err(e) = app.asset_protocol_scope().allow_directory(dir, true) {
        tracing::warn!("asset scope: {e}");
    }
}

fn window(app: &AppHandle, label: &str) -> Option<WebviewWindow> {
    app.get_webview_window(label)
}

/// Affiche et focalise la fenetre principale ; `route` (ex. `/settings`) est envoye au frontend
/// via l'evenement `navigate://to`.
pub fn open_main(app: &AppHandle, route: Option<&str>) {
    let Some(w) = window(app, "main") else { return };
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_focus();
    if let Some(r) = route {
        let _ = app.emit_to("main", "navigate://to", r);
    }
}

/// F-CAP-11 : fenetre legere centree, avec focus (seule exception a L-12).
/// Le chantier "capture" peut y ajouter la preselection du projet.
pub fn open_quick_note(app: &AppHandle) {
    let Some(w) = window(app, "quick-note") else { return };
    let _ = w.center();
    let _ = w.show();
    let _ = w.set_focus();
    let _ = app.emit_to("quick-note", "quick-note://opened", ());
}

/// Affiche/masque le widget et memorise le choix (`widget.visible`).
/// Respecte `--no-widget` / `--safe-mode`.
pub fn toggle_widget(app: &AppHandle) {
    let Some(w) = window(app, "widget") else { return };
    let visible = w.is_visible().unwrap_or(false);
    if !visible && !app.state::<AppState>().cli.widget_allowed() {
        return;
    }
    if visible { let _ = w.hide(); } else { let _ = w.show(); }
    sync_banner(app, app.state::<AppState>().recorder.is_recording());
    let app2 = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app2.state::<AppState>();
        let _ = state.settings.set("widget.visible", json!(!visible)).await;
    });
}


// ---------------------------------------------------------------------------
// Capture : enregistrement, widget, bandeau REC, sons, plein ecran
// ---------------------------------------------------------------------------

/// Appele par le tray et le raccourci global : demarre ou arrete l'enregistrement.
pub fn toggle_recording(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = crate::audio::recorder::toggle(&app).await {
            tracing::warn!("toggle_recording: {e}");
            let _ = app.emit("toast://show", json!({ "kind": "error", "message": e.to_string() }));
        }
    });
}

#[derive(Clone, Copy)]
pub enum Sound {
    Start,
    Stop,
    Cancel,
    Warn,
}

#[link(name = "kernel32")]
extern "system" {
    fn Beep(freq: u32, duration_ms: u32) -> i32;
}

/// Sons distincts (F-REC-04) : montant au demarrage, descendant a l'arret, grave a l'annulation.
pub fn beep(kind: Sound) {
    let seq: &'static [(u32, u32)] = match kind {
        Sound::Start => &[(660, 90), (880, 110)],
        Sound::Stop => &[(880, 90), (587, 130)],
        Sound::Cancel => &[(330, 220)],
        Sound::Warn => &[(740, 80), (740, 80)],
    };
    std::thread::spawn(move || {
        for (f, d) in seq {
            // SAFETY: appel Win32 sans pointeur.
            unsafe { Beep(*f, *d) };
        }
    });
}

const PASTILLE_PX: f64 = 48.0;
const PANEL_PX: (f64, f64) = (320.0, 400.0);
const MARGIN_PX: f64 = 16.0;

fn default_widget_pos(m: &Monitor, height_px: u32) -> PhysicalPosition<i32> {
    let wa = m.work_area();
    let margin = (MARGIN_PX * m.scale_factor()) as i32;
    PhysicalPosition::new(wa.position.x + margin, wa.position.y + wa.size.height as i32 - height_px as i32 - margin)
}

fn widget_size(expanded: bool) -> LogicalSize<f64> {
    if expanded { LogicalSize::new(PANEL_PX.0, PANEL_PX.1) } else { LogicalSize::new(PASTILLE_PX, PASTILLE_PX) }
}

/// Position sauvegardee pour ce moniteur (coin bas-gauche : x, bas), si encore visible a l'ecran.
fn saved_widget_pos(saved: &Value, m: &Monitor, height_px: u32) -> Option<PhysicalPosition<i32>> {
    let e = saved.get(m.name()?)?;
    let (x, bottom) = (e.get("x")?.as_i64()? as i32, e.get("bottom")?.as_i64()? as i32);
    let (mp, ms) = (m.position(), m.size());
    let inside = x >= mp.x && x < mp.x + ms.width as i32 - 20 && bottom > mp.y + 20 && bottom <= mp.y + ms.height as i32;
    inside.then(|| PhysicalPosition::new(x, bottom - height_px as i32))
}

/// Preparation des fenetres de capture au demarrage (avant l'affichage du widget).
pub fn init_capture_windows(app: &AppHandle) {
    let st = app.state::<AppState>();
    if let Some(w) = window(app, "widget") {
        // L-12 : le widget ne vole jamais le focus.
        let _ = w.set_focusable(false);
        let _ = w.set_size(widget_size(st.settings.get::<bool>("widget.expanded")));
        place_widget(app);
    }
    if let Some(b) = window(app, "rec-banner") {
        let _ = b.set_focusable(false);
    }
    spawn_fullscreen_watch(app.clone());
}

/// Place le widget : position sauvegardee du moniteur principal, sinon en bas a gauche au-dessus de la barre des taches.
pub fn place_widget(app: &AppHandle) {
    let Some(w) = window(app, "widget") else { return };
    let (Ok(size), Ok(monitors)) = (w.outer_size(), w.available_monitors()) else { return };
    let saved = app.state::<AppState>().settings.get_value("widget.position").unwrap_or(Value::Null);
    let primary = w.primary_monitor().ok().flatten();
    let mut ordered: Vec<&Monitor> = monitors.iter().collect();
    if let Some(p) = &primary {
        ordered.sort_by_key(|m| m.name() != p.name());
    }
    for m in &ordered {
        if let Some(pos) = saved_widget_pos(&saved, m, size.height) {
            let _ = w.set_position(pos);
            return;
        }
    }
    if let Some(m) = ordered.first() {
        let _ = w.set_position(default_widget_pos(m, size.height));
    }
}

/// Redimensionne le widget (pastille 48 px / panneau 320x400) en gardant le coin bas-gauche, dans l'ecran.
pub fn widget_set_expanded(app: &AppHandle, expanded: bool) {
    let Some(w) = window(app, "widget") else { return };
    let (Ok(pos), Ok(old)) = (w.outer_position(), w.outer_size()) else { return };
    let _ = w.set_size(widget_size(expanded));
    let Ok(new) = w.outer_size() else { return };
    let (mut x, mut y) = (pos.x, pos.y + old.height as i32 - new.height as i32);
    if let Ok(Some(m)) = w.current_monitor() {
        let wa = m.work_area();
        x = x.clamp(wa.position.x, (wa.position.x + wa.size.width as i32 - new.width as i32).max(wa.position.x));
        y = y.clamp(wa.position.y, (wa.position.y + wa.size.height as i32 - new.height as i32).max(wa.position.y));
    }
    let _ = w.set_position(PhysicalPosition::new(x, y));
}

/// Memorise la position du widget pour son moniteur (cle = nom du moniteur).
pub async fn widget_save_position(app: &AppHandle) {
    let Some(w) = window(app, "widget") else { return };
    let (Ok(pos), Ok(size), Ok(Some(m))) = (w.outer_position(), w.outer_size(), w.current_monitor()) else { return };
    let Some(name) = m.name().cloned() else { return };
    let st = app.state::<AppState>();
    let mut map = st.settings.get_value("widget.position").and_then(|v| v.as_object().cloned()).unwrap_or_default();
    map.insert(name, json!({ "x": pos.x, "bottom": pos.y + size.height as i32 }));
    let _ = st.settings.set("widget.position", Value::Object(map)).await;
}

/// « Reinitialiser la position » (menu contextuel du widget, F-WID-02).
pub async fn widget_reset_position(app: &AppHandle) {
    let Some(w) = window(app, "widget") else { return };
    let (Ok(size), Ok(Some(m))) = (w.outer_size(), w.current_monitor()) else { return };
    let st = app.state::<AppState>();
    let mut map = st.settings.get_value("widget.position").and_then(|v| v.as_object().cloned()).unwrap_or_default();
    if let Some(name) = m.name() {
        map.remove(name);
    }
    let _ = st.settings.set("widget.position", Value::Object(map)).await;
    let _ = w.set_position(default_widget_pos(&m, size.height));
}

/// Bandeau rouge « REC » : visible seulement si on enregistre ET que le widget est masque (F-REC-05).
pub fn sync_banner(app: &AppHandle, recording: bool) {
    let Some(b) = window(app, "rec-banner") else { return };
    let st = app.state::<AppState>();
    let widget_hidden = window(app, "widget").is_none_or(|w| !w.is_visible().unwrap_or(false));
    let want = recording && widget_hidden && st.settings.flag("widget.rec_banner");
    let visible = b.is_visible().unwrap_or(false);
    if want && !visible {
        if let (Ok(Some(m)), Ok(size)) = (b.primary_monitor(), b.outer_size()) {
            let wa = m.work_area();
            let x = wa.position.x + (wa.size.width as i32 - size.width as i32) / 2;
            let _ = b.set_position(PhysicalPosition::new(x, wa.position.y));
        }
        let _ = b.show();
    } else if !want && visible {
        let _ = b.hide();
    }
}

/// Plein ecran / presentation / jeu D3D au premier plan ?
fn foreground_is_fullscreen() -> bool {
    use ::windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN};
    // SAFETY: appel Win32 sans argument.
    unsafe { SHQueryUserNotificationState() }
        .map(|s| s == QUNS_BUSY || s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE)
        .unwrap_or(false)
}

/// F-WID-07 : masque le widget quand une application plein ecran passe devant (sonde toutes les 2 s).
fn spawn_fullscreen_watch(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut hidden_by_us = false;
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let st = app.state::<AppState>();
            let Some(w) = window(&app, "widget") else { break };
            let hide = st.settings.flag("widget.auto_hide_fullscreen") && foreground_is_fullscreen();
            if hide && w.is_visible().unwrap_or(false) {
                let _ = w.hide();
                hidden_by_us = true;
            } else if !hide && hidden_by_us {
                hidden_by_us = false;
                if st.settings.get::<bool>("widget.visible") && st.cli.widget_allowed() {
                    let _ = w.show();
                }
            }
            if hidden_by_us {
                sync_banner(&app, st.recorder.is_recording());
            }
        }
    });
}
