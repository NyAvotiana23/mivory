//! Feature flags (PRD 9.3). Etat persiste dans `feature_flags` (seulement les valeurs modifiees).
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct FlagDef {
    pub key: &'static str,
    pub default: bool,
    /// Description francaise affichee dans Parametres > Avance.
    pub description: &'static str,
}

pub const FLAGS: &[FlagDef] = &[
    FlagDef { key: "tasks.auto_accept", default: true, description: "Taches IA creees en « A faire » (sinon « Proposee »)." },
    FlagDef { key: "tasks.dedupe", default: true, description: "Detection des doublons avant creation de taches." },
    FlagDef { key: "ai.fallback_enabled", default: true, description: "Utilise le profil de secours en cas d'echec." },
    FlagDef { key: "widget.rec_banner", default: true, description: "Bandeau rouge si le widget est masque pendant l'enregistrement." },
    FlagDef { key: "widget.auto_hide_fullscreen", default: true, description: "Masque le widget en plein ecran." },
    FlagDef { key: "digest.enabled", default: true, description: "Envoi du recapitulatif quotidien." },
    FlagDef { key: "notifications.toasts", default: true, description: "Notifications Windows." },
    FlagDef { key: "audio.integrity_check_on_start", default: true, description: "Verification des fichiers audio au demarrage." },
    FlagDef { key: "experimental.day_plan", default: false, description: "Suggestion IA « Plan de la journee » (P2)." },
    FlagDef { key: "experimental.local_whisper", default: false, description: "STT local (P2)." },
];

pub fn find(key: &str) -> Option<&'static FlagDef> {
    FLAGS.iter().find(|f| f.key == key)
}
