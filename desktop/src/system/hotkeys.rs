//! Raccourcis globaux (L-09 : modificateur + touche uniquement, jamais de hook clavier global).
//! Echap et 1-9 ne sont enregistres que pendant un enregistrement.
use super::windows;
use crate::app_state::AppState;
use crate::audio::recorder;
use serde_json::json;
use std::str::FromStr;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tokio::sync::broadcast::error::RecvError;

pub const KEYS: [&str; 4] = ["hotkey.voice_toggle", "hotkey.text_note", "hotkey.toggle_widget", "hotkey.open_app"];

/// Combinaisons reservees par Windows ou qui casseraient des raccourcis universels.
const RESERVED: &[&str] = &[
    "Ctrl+Alt+Delete", "Ctrl+Shift+Escape", "Alt+Tab", "Alt+F4", "Alt+Escape", "Alt+Space", "Ctrl+Escape",
    "Ctrl+C", "Ctrl+V", "Ctrl+X", "Ctrl+Z", "Ctrl+Y", "Ctrl+A", "Ctrl+S",
    "Super+L", "Super+D", "Super+E", "Super+R", "Super+M", "Super+I", "Super+A", "Super+S", "Super+X",
    "Super+V", "Super+P", "Super+K", "Super+U", "Super+G", "Super+H", "Super+Tab", "Super+Space",
];

static REGISTERED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Forme canonique « Ctrl+Alt+Shift+Super+Touche ».
pub fn normalize(combo: &str) -> Result<String, String> {
    let parts: Vec<&str> = combo.split('+').map(str::trim).collect();
    if parts.len() < 2 || parts.iter().any(|p| p.is_empty()) {
        return Err("Un modificateur (Ctrl, Alt, Maj) et une touche sont requis, par exemple Ctrl+Alt+N.".into());
    }
    let (key, mods) = parts.split_last().unwrap();
    let mut flags = [false; 4]; // Ctrl, Alt, Shift, Super
    for m in mods {
        match m.to_lowercase().as_str() {
            "ctrl" | "control" => flags[0] = true,
            "alt" | "option" => flags[1] = true,
            "shift" => flags[2] = true,
            "super" | "win" | "meta" | "cmd" | "command" => flags[3] = true,
            other => return Err(format!("« {other} » n'est pas un modificateur.")),
        }
    }
    let key = match key.to_lowercase().as_str() {
        "esc" => "Escape".to_string(),
        "del" => "Delete".to_string(),
        k if k.chars().count() == 1 => k.to_uppercase(),
        k if k.starts_with('f') && k[1..].parse::<u8>().is_ok() => k.to_uppercase(),
        k => k[..1].to_uppercase() + &k[1..],
    };
    let names = ["Ctrl", "Alt", "Shift", "Super"];
    let mut out: Vec<&str> = names.iter().zip(flags).filter(|(_, f)| *f).map(|(n, _)| *n).collect();
    if out.is_empty() {
        return Err("Au moins un modificateur est requis.".into());
    }
    out.push(&key);
    let s = out.join("+");
    Shortcut::from_str(&s).map_err(|_| format!("Touche non reconnue : {key}."))?;
    Ok(s)
}

/// Normalise et refuse les combinaisons reservees ou deja prises par un autre raccourci de Mivory.
pub fn validate(combo: &str, key: Option<&str>, get: impl Fn(&str) -> String) -> Result<String, String> {
    let norm = normalize(combo)?;
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(&norm)) {
        return Err(format!("{norm} est réservé par Windows ou le système."));
    }
    for other in KEYS.iter().filter(|k| Some(**k) != key) {
        if normalize(&get(other)).is_ok_and(|n| n.eq_ignore_ascii_case(&norm)) {
            return Err(format!("{norm} est déjà utilisé par un autre raccourci de Mivory."));
        }
    }
    Ok(norm)
}

/// Validation complete pour l'interface : regles ci-dessus + essai reel d'enregistrement aupres de Windows.
pub fn check(app: &AppHandle, combo: &str, key: Option<&str>) -> Result<String, String> {
    let st = app.state::<AppState>();
    let norm = validate(combo, key, |k| st.settings.get::<String>(k))?;
    let gs = app.global_shortcut();
    // Deja enregistre par nous pour ce meme raccourci : pas de conflit.
    if key.is_some_and(|k| normalize(&st.settings.get::<String>(k)).is_ok_and(|n| n == norm)) {
        return Ok(norm);
    }
    gs.register(norm.as_str()).map_err(|_| format!("{norm} est déjà utilisé par une autre application."))?;
    let _ = gs.unregister(norm.as_str());
    Ok(norm)
}

fn run(app: &AppHandle, key: &str) {
    match key {
        "hotkey.voice_toggle" => windows::toggle_recording(app),
        "hotkey.text_note" => windows::open_quick_note(app),
        "hotkey.toggle_widget" => windows::toggle_widget(app),
        _ => windows::open_main(app, None),
    }
}

/// (Re)enregistre les 4 raccourcis. Retourne les erreurs (cle, message). Inactif en --safe-mode.
pub fn apply_all(app: &AppHandle) -> Vec<(String, String)> {
    let st = app.state::<AppState>();
    let gs = app.global_shortcut();
    for old in REGISTERED.lock().unwrap().drain(..) {
        let _ = gs.unregister(old.as_str());
    }
    if st.cli.safe_mode {
        return Vec::new();
    }
    let mut errors = Vec::new();
    for key in KEYS {
        let combo = match validate(&st.settings.get::<String>(key), Some(key), |k| st.settings.get::<String>(k)) {
            Ok(c) => c,
            Err(e) => {
                errors.push((key.to_string(), e));
                continue;
            }
        };
        let app2 = app.clone();
        let res = gs.on_shortcut(combo.as_str(), move |_, _, ev| {
            if ev.state() == ShortcutState::Pressed {
                run(&app2, key);
            }
        });
        match res {
            Ok(()) => REGISTERED.lock().unwrap().push(combo),
            Err(_) => errors.push((key.to_string(), format!("{combo} est déjà utilisé par une autre application."))),
        }
    }
    errors
}

fn report(app: &AppHandle, errors: Vec<(String, String)>) {
    for (key, msg) in errors {
        tracing::warn!("hotkey {key}: {msg}");
        let _ = app.emit("toast://show", json!({ "kind": "error", "message": format!("Raccourci indisponible : {msg}") }));
    }
}

/// Enregistre au demarrage puis suit les changements de parametres (application immediate).
pub fn spawn_sync(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let st = app.state::<AppState>();
        let mut rx = st.settings.subscribe();
        report(&app, apply_all(&app));
        loop {
            match rx.recv().await {
                Ok(c) if !c.is_flag && KEYS.contains(&c.key.as_str()) => report(&app, apply_all(&app)),
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => break,
            }
        }
    });
}

// ---- touches temporaires pendant l'enregistrement : Echap (annuler) et 1..n (projets favoris) ----

pub fn register_recording_keys(app: &AppHandle, n_favorites: usize) {
    let gs = app.global_shortcut();
    let a = app.clone();
    let _ = gs.on_shortcut("Escape", move |_, _, ev| {
        if ev.state() == ShortcutState::Pressed {
            let a = a.clone();
            tauri::async_runtime::spawn(async move { recorder::on_escape(&a).await });
        }
    });
    for n in 1..=n_favorites.min(9) {
        let a = app.clone();
        let _ = gs.on_shortcut(n.to_string().as_str(), move |_, _, ev| {
            if ev.state() == ShortcutState::Pressed {
                let a = a.clone();
                tauri::async_runtime::spawn(async move { recorder::set_project_by_favorite_index(&a, n).await });
            }
        });
    }
}

pub fn unregister_recording_keys(app: &AppHandle) {
    let gs = app.global_shortcut();
    let _ = gs.unregister("Escape");
    for n in 1..=9 {
        let _ = gs.unregister(n.to_string().as_str());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults(k: &str) -> String {
        match k {
            "hotkey.voice_toggle" => "Ctrl+Alt+N",
            "hotkey.text_note" => "Ctrl+Alt+T",
            "hotkey.toggle_widget" => "Ctrl+Alt+W",
            _ => "Ctrl+Alt+P",
        }
        .into()
    }

    #[test]
    fn normalizes_and_orders_modifiers() {
        assert_eq!(normalize("alt + ctrl+n").unwrap(), "Ctrl+Alt+N");
        assert_eq!(normalize("Win+Shift+f5").unwrap(), "Shift+Super+F5");
        assert_eq!(normalize("ctrl+esc").unwrap(), "Ctrl+Escape");
    }

    #[test]
    fn rejects_malformed() {
        assert!(normalize("N").is_err());
        assert!(normalize("Ctrl+").is_err());
        assert!(normalize("Ctrl+Alt").is_err());
        assert!(normalize("Foo+N").is_err());
    }

    #[test]
    fn rejects_reserved_and_duplicates() {
        assert!(validate("Win+L", None, defaults).is_err());
        assert!(validate("ctrl+alt+delete", None, defaults).is_err());
        assert!(validate("Ctrl+Alt+T", Some("hotkey.voice_toggle"), defaults).unwrap_err().contains("déjà"));
        // Son propre raccourci actuel reste valide.
        assert_eq!(validate("Ctrl+Alt+N", Some("hotkey.voice_toggle"), defaults).unwrap(), "Ctrl+Alt+N");
        assert_eq!(validate("Ctrl+Shift+K", None, defaults).unwrap(), "Ctrl+Shift+K");
    }
}
