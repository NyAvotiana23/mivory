# ai-note

Application de bureau Windows (Tauri 2 + React) : capture vocale ou texte en une seconde, transcription et analyse IA, tâches créées automatiquement. Voir `PRD.md`.

## Prérequis

- Node 20+ et npm
- Rust stable (MSVC) + Visual Studio Build Tools (charge de travail C++)
- WebView2 (inclus dans Windows 11)

## Développement

```bash
npm install
npm run tauri dev        # lance l'application
npm run build            # vérifie les types et construit le frontend
cd desktop && cargo test
```

Arguments de lancement : `--minimized`, `--no-widget`, `--data-dir <chemin>`, `--log-level <niveau>`, `--safe-mode`.

## Installeur

```bash
npm run tauri build      # produit l'installeur NSIS (installation par utilisateur)
```

## Mises à jour

L'updater lit `https://github.com/OWNER/ai-note/releases/latest/download/latest.json`.
Avant la première publication : remplacer `OWNER` (propriétaire du dépôt GitHub) dans `desktop/tauri.conf.json`,
générer une clé avec `npx tauri signer generate` et renseigner `pubkey`. La clé privée va dans le secret GitHub `TAURI_SIGNING_PRIVATE_KEY`.

## Installation (utilisateur)

1. Télécharger `ai-note_x.y.z_x64-setup.exe` depuis les [Releases GitHub](../../releases) et le lancer. Aucun droit administrateur n'est demandé (installation par utilisateur) ; WebView2 s'installe automatiquement si besoin.
2. **SmartScreen** : l'exécutable n'est pas signé (Authenticode, P2). Si Windows affiche « Windows a protégé votre ordinateur » : cliquer sur **Informations complémentaires**, puis **Exécuter quand même**.
3. Au premier lancement, un assistant guide la configuration (langues, micro, jeton Hugging Face, raccourcis, projet par défaut, e-mail).
4. Mises à jour : **Paramètres → Général → Rechercher une mise à jour** (vérification aussi au démarrage), puis **Installer et redémarrer**. Sans clé de mise à jour configurée (voir plus bas), la vérification est simplement indisponible.

### Désinstallation

Le désinstalleur propose la case **« Supprimer les données de l'application »**, **décochée par défaut** : les données sont donc conservées (équivalent de « Conserver mes données » coché). Cochée, elle supprime `%APPDATA%\ai-note` et `%LOCALAPPDATA%\ai-note` (voir `desktop/installer-hooks.nsh`). Un dossier audio déplacé hors de `%APPDATA%` n'est jamais supprimé.

## Où vont mes données

| Quoi | Où |
|---|---|
| Base SQLite, paramètres | `%APPDATA%\ai-note\data\` |
| Audio (FLAC) | `%APPDATA%\ai-note\audio\` (déplaçable : Paramètres → Données) |
| Sauvegardes (7 jours de base, `.zip` manuels) | `%APPDATA%\ai-note\backups\` |
| Journaux (sans contenu de notes) | `%LOCALAPPDATA%\ai-note\logs\` |
| Mots de passe et jetons (Hugging Face, SMTP) | Gestionnaire d'identifiants Windows, service `ai-note` — jamais dans les exports ni les sauvegardes |

`--data-dir <chemin>` remplace la racine. Réseau : l'audio part vers le fournisseur de transcription, le texte vers le fournisseur d'analyse, le récapitulatif vers votre serveur SMTP. Aucune télémétrie.

Restauration d'une sauvegarde `.zip` : elle est validée puis appliquée **au redémarrage** (l'ancienne base est conservée dans `backups\prerestore-*`).

## Transcription locale (Whisper)

Par défaut, les notes vocales sont transcrites sur la machine avec [faster-whisper](https://github.com/SYSTRAN/faster-whisper) (profil `stt-whisper-local`, modèle `small`, CPU, int8). Aucun audio ne quitte le PC.

```bash
pip install faster-whisper
```

Le modèle est téléchargé au premier usage. Dans **Paramètres → IA**, le profil permet de changer le modèle (`base`, `small`, `medium`, `large-v3`), `python` (chemin de l'exécutable), `device` (`cpu` ou `cuda`), `compute_type` et `language`. Si Python ou faster-whisper manque, l'appli bascule sur le profil Hugging Face (`stt-default`) quand le secours est activé.

## Analyse par une IA externe (copier-coller)

Sur la page d'une note, **Copier le prompt** met dans le presse-papiers les consignes, le schéma JSON attendu, le contexte (date, projet, tâches ouvertes) et le texte. Collez-le dans n'importe quelle IA (ChatGPT, Claude, Le Chat…), puis **Coller la réponse** : le JSON est validé et les tâches sont créées comme avec l'analyse automatique. Via le serveur MCP, un assistant fait la même chose avec `notes_analysis_prompt` puis `notes_apply_analysis`.

## Récapitulatif quotidien par Gmail

1. Activer la **validation en deux étapes** sur le compte Google.
2. myaccount.google.com → Sécurité → **Mots de passe des applications** : en créer un pour « ai-note » (16 caractères).
3. Dans ai-note : **Paramètres → Notifications → E-mail**, bouton **Gmail** (`smtp.gmail.com`, port 587, STARTTLS), saisir l'adresse Gmail, coller le mot de passe d'application, **Envoyer un e-mail de test**.
4. Régler l'heure (07:00 par défaut), les sections et les projets ; **Aperçu** et **Envoyer maintenant** pour vérifier.

Le mot de passe normal du compte ne fonctionne pas.

## Publier une version (maintenance)

Une seule fois :

```bash
npx tauri signer generate -w ~/.tauri/ai-note.key     # génère la clé de signature des mises à jour
```

1. Coller la clé **publique** dans `plugins.updater.pubkey` de `desktop/tauri.conf.json` et remplacer `OWNER` dans `endpoints`.
2. Dans GitHub → Settings → Secrets : `TAURI_SIGNING_PRIVATE_KEY` (contenu du fichier `.key`) et `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. La clé privée ne va jamais dans le dépôt.

À chaque version : mettre à jour `version` (`package.json`, `desktop/Cargo.toml`, `desktop/tauri.conf.json`), puis

```bash
git tag v0.2.0 && git push origin v0.2.0
```

`.github/workflows/release.yml` construit l'installeur NSIS, signe les paquets de mise à jour et crée la GitHub Release avec `latest.json`. `.github/workflows/ci.yml` (tsc, vitest, cargo test, gitleaks, `cargo deny check licenses`) tourne sur chaque push et pull request.

## Licence

MIT
