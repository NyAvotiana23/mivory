# ai-note — Reste à faire

État au 2026-11-12 (branche `feat/mcp-server`). Référence : `PRD.md` v0.4.

## 1. Bloquant

| # | Point | Action |
|---|---|---|
B1 à B4 résolus le 2026-10-22 : Build Tools réparés, `cargo check --all-targets` propre, `cargo test` 59 tests OK. Corrigés au passage : API zip (`backup.rs`), soustraction chrono (tests `jobs/queue.rs`), `AppState.recorder` (tests `digest.rs`), date du sujet de mail (test), bug SQL `NULL` dans `tasks::my_day` (retards non listés quand `planned_date` vide), et schéma d'analyse : une date invalide est ignorée par `valid_date` au lieu de rejeter toute l'analyse.

| # | Point | Action |
|---|---|---|
| B5 | Application jamais lancée avec l'interface (`npx tauri dev`). Le backend, lui, a démarré : test de bout en bout du serveur MCP. | Valider le parcours de bout en bout (section 4). |

## 1 bis. Serveur MCP (accès Claude / ChatGPT)

- Code : `desktop/src/mcp.rs` (rmcp 3.6, Streamable HTTP sur `127.0.0.1:<mcp.port>/mcp`, jeton Bearer `mcp_token` dans le Gestionnaire d'identifiants). Interface : Paramètres > Avancé > Assistants IA.
- Désactivé par défaut (`mcp.enabled`). Lu au démarrage : changer le réglage demande un redémarrage.
- 30 outils (lecture + écritures sûres). Pas de vidage de corbeille, de suppression de projet ou de colonne, ni d'accès aux paramètres, secrets, sauvegardes ou fichiers.
- Vérifié : 401 sans jeton, 403 si l'en-tête Host n'est pas local, `initialize`, `tools/list`, création de note et de tâche, `tasks_update` avec `null`.
- Phase 2, ChatGPT et claude.ai web : il faut une URL HTTPS publique (tunnel `cloudflared`) et OAuth 2.1 ; le jeton seul ne suffit pas. Il faudra aussi ajouter le domaine public à `allowed_hosts`.

## 2. Vérifié

- `npx tsc --noEmit`, `npx vite build` : OK.
- `npx vitest run` : 13 tests OK (kanban, calendrier, surlignage de recherche, format).
- `cargo check --all-targets` propre, `cargo test` : 63 tests OK.
- Clés i18n présentes en FR et EN pour les appels statiques `t("…")`.

## 3. Fonctionnalités : écarts et points incomplets

### Écarts au PRD

| Réf. PRD | Écart | Proposition |
|---|---|---|
| F-DIST-05 | Updater inactif : `plugins.updater.pubkey` vide, `OWNER` à remplacer dans l'endpoint, `createUpdaterArtifacts=false`. | `npx tauri signer generate`, clé privée dans GitHub Secrets, mise à jour de `tauri.conf.json`. |
| F-AI-14 | Le dictionnaire n'est pas injecté dans le STT `hf_asr` : l'API n'a pas de paramètre `prompt`. Il l'est pour le STT compatible OpenAI et pour le LLM. | Limite de l'API, à documenter. |
| 9.7 / D15 | Modèles LLM provisoires : `Qwen/Qwen2.5-72B-Instruct` (défaut) et `meta-llama/Llama-3.3-70B-Instruct` (secours). | Lancer `cargo run --bin llm-bench -- --profiles …` sur les 30 notes de `tests/fixtures/bench/notes.jsonl`. |
| 8.2 | Pas de tauri-specta : les types TS de `src/lib/api.ts` sont écrits à la main. | Risque de dérive Rust ↔ TS, à surveiller. |
| F-KAN-03 | Les colonnes se réordonnent par « déplacer à gauche/droite », pas par glisser-déposer. | Suffisant pour la 1.0. |

### Fait le 2026-11-12 (compilé et testé en unitaire, pas encore vu à l'écran)

- F-NOTIF-01 : heure d'échéance optionnelle (`tasks.due_time`, migration `0002`), champ dans la fiche tâche, toast « échéance dans l'heure » (un par échéance, `scheduler.rs`).
- F-TASK-04 : bouton « Annuler » dans le toast de suppression de tâche (`deleteTask` dans `features/tasks/hooks.ts`).
- Tray et toasts du planificateur traduits selon `app.ui_language` (`desktop/src/i18n.rs`) ; le menu se retraduit quand le réglage change.
- F-AUD-03 / S1 : le dossier audio effectif est ajouté au scope asset au démarrage et après un déplacement.
- F-DIST-01 : `assetNamePattern: ai-note-setup-[version][ext]` dans `release.yml`.
- Recherche de tâches et calque « Terminées » du planning filtrés en SQL (`TaskFilters.query`, `completed_from`, `completed_to`).
- Déplacement du dossier audio refusé pendant un enregistrement.
- Restauration d'une version de note : attend la sauvegarde automatique en cours.

### À vérifier à l'exécution (jamais testé en vrai)

- Dialogues de fichier ouverts côté Rust (`dialog_pick`) : modaux sur la fenêtre principale, annulation, filtres.
- Rappel d'échéance : toast affiché une seule fois, respect du mode « Ne pas déranger ».
- Menu du tray en anglais après changement de langue, sans redémarrage.
- Lecture audio après déplacement du dossier sur un autre disque.
- Nom de l'installeur et `latest.json` produits par `release.yml` avec `assetNamePattern`.

- Hugging Face ASR : `return_timestamps` et `language` sont passés en query string. Vérifier que le routeur les prend en compte.
- Découpage audio en segments de 30 s avec 1 s de chevauchement : vérifier sur un vrai enregistrement que le dédoublonnage du texte (`join_dedup`) suffit.
- Widget : `set_focusable(false)` (L-12), position par écran, DPI 100–200 %, multi-écrans.
- Détection du plein écran (`SHQueryUserNotificationState`).
- Sons `Beep` (démarrage, arrêt, annulation, alerte) : audibles sur toutes les configurations ?
- Échap avec double appui sous 3 s, touches `1`–`9` actives seulement pendant l'enregistrement.
- Glisser-déposer du kanban (dnd-kit), éditeur TipTap, forme d'onde wavesurfer, styles FullCalendar en thème clair et sombre.
- SMTP Gmail : STARTTLS 587 avec mot de passe d'application.
- Restauration d'une sauvegarde : `restore-pending.zip` appliqué au démarrage, puis relance.
- Désinstallation NSIS : case « Supprimer les données » décochée par défaut, et hook `installer-hooks.nsh`.
- Mise à jour depuis GitHub Releases (après F-DIST-05).

### Raccourcis assumés (commentaires `ponytail:` dans le code)

| Fichier | Limite | Quand corriger |
|---|---|---|
| `desktop/src/audio/flac.rs:106` | Tout le PCM est chargé en mémoire à l'encodage (~30 Mo pour 15 min). | Si la durée max dépasse ~1 h. |
| `desktop/src/scheduler.rs` (boucle `run`) | Les réessais SMTP dorment dans la boucle du planificateur, qui retarde les autres ticks d'environ 3 min. | Si ça gêne : déplacer dans une tâche dédiée. |
| `desktop/src/ai/chunking.rs` (`run_chunked`) | Le texte est dédoublonné (jusqu'à 8 mots identiques à la jonction), pas les segments horodatés. | Si la lecture synchronisée des segments gêne. |

## 4. Recette à faire (parcours PRD)

1. Premier lancement : assistant (langues, micro, jeton `hf_…`, test STT/LLM, raccourcis, projet par défaut, e-mail).
2. `Ctrl+Alt+N` → widget rouge « REC », chronomètre, VU-mètre, tray rouge, son → `Ctrl+Alt+N` → toast « Note enregistrée dans <Projet> » → transcription → analyse → tâches en « À faire ».
3. Note texte `Ctrl+Alt+T`, `Ctrl+Entrée`.
4. Projet sélectionné conservé après un redémarrage ; retour au projet par défaut si le projet est archivé.
5. Hors-ligne : capture OK, file d'attente, traitement au retour du réseau.
6. Ré-analyse : les tâches IA modifiées par l'utilisateur sont conservées (L-04).
7. Kanban, planning (glisser une tâche sur un autre jour), Ma journée, recherche `Ctrl+K`.
8. Récapitulatif : aperçu, envoi immédiat, envoi planifié à 07:00, rattrapage avant midi, un seul par jour.
9. Bibliothèque audio : intégrité, export dataset puis `datasets.load_dataset("audiofolder", data_dir=...)`.
10. Sauvegarde et restauration sur un autre poste.
11. Installeur sur un poste sans droits admin, avec WebView2 absent.
12. Mesures : RAM au repos < 150 Mo, démarrage d'enregistrement < 300 ms, fenêtre principale < 1 s.

## 5. Sécurité

| # | Point | Gravité | Action |
|---|---|---|---|
| S1 | Scope asset : seul le dossier audio est servi (`$DATA/ai-note/audio/**` + ajout dynamique du dossier effectif). | Fait | — |
| S2 | Une capability par fenêtre : `main` complète, `widget` / `quick-note` / `rec-banner` minimales. `dialog:default` retiré. | Fait | — |
| S3 | Les chemins viennent d'un dialogue ouvert côté Rust (`system/dialog.rs`) et sont à usage unique (`AppState.picked`). Les 7 commandes concernées refusent tout autre chemin. La restauration ne lit du zip que `manifest.json`, `ai-note.db` et le nom de fichier des entrées `audio/`. | Fait | — |
| S4 | CSP : `style-src 'unsafe-inline'`, requis par TipTap et FullCalendar. Le reste est strict (`script-src 'self'`, `object-src 'none'`). | Faible | Accepté. |
| S5 | `mail/render.rs` : titres, sous-titres et date passent par `esc`, les couleurs par `safe_color`. | Vérifié | — |
| S6 | `settings_export` et les sauvegardes ne contiennent que la table des paramètres ; les secrets restent dans le Gestionnaire d'identifiants. | Vérifié | — |
| S7 | Aucun `tracing::` ne journalise `content`, `transcript` ou `text` (grep du 2026-11-12). | Vérifié | — |
| S8 | HTTPS obligatoire vers les fournisseurs IA. HTTP accepté seulement pour `localhost` / `127.0.0.1` (Ollama, LM Studio). | OK | Test unitaire présent. |
| S9 | Exécutable non signé : avertissement SmartScreen. | Connu (P2) | Signature Authenticode après la 1.0. |
| S10 | Dépôt public : aucun secret commité. `.gitignore` couvre `*.db`, `*.flac`, `.env`. gitleaks et `cargo deny` sont dans la CI. | OK | Activer les GitHub Secrets `TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)`. |
| S11 | Mise à jour : sans `pubkey`, aucune vérification de signature possible (l'updater est désactivé). | Bloquant pour F-DIST-05 | Voir F-DIST-05. |

## 6. Limites connues (par conception ou hors 1.0)

- **Malgache** : la qualité du STT dépend du modèle. Prévoir un profil STT dédié à `mg` (modèle Whisper fine-tuné du Hub) et le dictionnaire personnel.
- **Palier gratuit Hugging Face** : erreurs 429/503 possibles. Elles sont gérées par la file de jobs, 3 réessais (30 s, 2 min, 8 min) et le profil de secours.
- Le profil de secours n'est utilisé que pour les erreurs non réseau. Hors-ligne, la note attend.
- Les notes ne sont jamais purgées automatiquement : la corbeille se vide à la main (L-06). Le disque grossit d'environ 11 Go/an pour 30 min de notes par jour.
- Pas d'écoute permanente, pas de hook clavier global : `RegisterHotKey` uniquement (L-01, L-09).
- Un seul e-mail automatique par jour (L-11).
- Hors périmètre 1.0 (P2) : synchro Google Calendar / Outlook, STT local whisper.cpp, interface en malgache, tâches récurrentes, plan de la journée IA, limite WIP, ancrage magnétique du widget, pièces jointes, version portable, signature Authenticode, suivi de consommation IA.
