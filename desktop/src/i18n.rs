//! Textes affiches par le backend hors webview : menu de la zone de notification et toasts Windows.
//! Langue = `app.ui_language` (fr | en). Les textes du webview restent dans `src/i18n/{fr,en}.json`.
use crate::app_state::AppState;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Msg {
    TrayOpen,
    TrayVoiceStart,
    TrayVoiceStop,
    TrayText,
    TrayWidget,
    TraySettings,
    TrayQuit,
    /// Suivi de ` — MM:SS`.
    TrayRecording,
    /// `{n}` = nombre de fichiers.
    AudioIntegrity,
    DigestFailed,
    /// `{n}` = seuil en Go.
    LowDisk,
    /// `{n}` = nombre de taches.
    DueSoon,
}

pub fn is_en(state: &AppState) -> bool {
    state.settings.get::<String>("app.ui_language") == "en"
}

pub fn text(en: bool, m: Msg) -> &'static str {
    use Msg::*;
    match (m, en) {
        (TrayOpen, false) => "Ouvrir ai-note",
        (TrayOpen, true) => "Open ai-note",
        (TrayVoiceStart, false) => "Démarrer une note vocale",
        (TrayVoiceStart, true) => "Start a voice note",
        (TrayVoiceStop, false) => "Arrêter la note vocale",
        (TrayVoiceStop, true) => "Stop the voice note",
        (TrayText, false) => "Nouvelle note texte",
        (TrayText, true) => "New text note",
        (TrayWidget, false) => "Afficher/Masquer le widget",
        (TrayWidget, true) => "Show/Hide the widget",
        (TraySettings, false) => "Paramètres",
        (TraySettings, true) => "Settings",
        (TrayQuit, false) => "Quitter",
        (TrayQuit, true) => "Quit",
        (TrayRecording, false) => "Enregistrement en cours",
        (TrayRecording, true) => "Recording",
        (AudioIntegrity, false) => "{n} fichier(s) audio manquant(s) ou corrompu(s). Voir Bibliothèque audio.",
        (AudioIntegrity, true) => "{n} audio file(s) missing or corrupted. See Audio library.",
        (DigestFailed, false) => "Échec de l'envoi du récapitulatif quotidien. Voir Paramètres → Notifications.",
        (DigestFailed, true) => "The daily digest could not be sent. See Settings → Notifications.",
        (LowDisk, false) => "Espace disque faible (moins de {n} Go) pour les enregistrements audio.",
        (LowDisk, true) => "Low disk space (less than {n} GB) for audio recordings.",
        (DueSoon, false) => "{n} tâche(s) à échéance dans l'heure.",
        (DueSoon, true) => "{n} task(s) due within the hour.",
    }
}

/// Texte avec `{n}` remplace.
pub fn text_n(en: bool, m: Msg, n: impl std::fmt::Display) -> String {
    text(en, m).replace("{n}", &n.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_is_replaced_in_both_languages() {
        assert_eq!(text_n(false, Msg::DueSoon, 2), "2 tâche(s) à échéance dans l'heure.");
        assert_eq!(text_n(true, Msg::LowDisk, 5), "Low disk space (less than 5 GB) for audio recordings.");
    }
}
