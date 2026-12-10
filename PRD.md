# PRD — Mivory : planification assistée par IA (application de bureau Windows)

| Champ | Valeur |
|---|---|
| Version | 0.4 |
| Date | 2026-10-21 |
| Statut | Choix structurants validés (section 18). Seul le modèle LLM reste à choisir, par banc d'essai pendant M2. |
| Plateforme | Windows 10 (22H2) et Windows 11, x64. Application de bureau native. Pas de version web. |
| Nom | **Mivory** |
| Usage | Personnel, mais distribué sous forme d'installeur `.exe` installable sur d'autres postes Windows |
| Périmètre de livraison | Périmètre 1.0 complet (toutes les fonctionnalités P0 et P1) |

### Historique des versions

| Version | Changements |
|---|---|
| 0.1 | Brouillon initial. |
| 0.2 | Choix validés : Tauri (Rust + React). IA cloud via Hugging Face, couche fournisseurs générique et interchangeable. Projet par défaut obligatoire, pas de note « dispersée ». Système de paramètres et de feature flags. Raccourci bascule `Ctrl+Alt+N` configurable, indicateur d'enregistrement renforcé. Notes vocales et texte. Tâches IA ajoutées automatiquement. Langues FR / MG / EN. Audio conservé en permanence (bibliothèque audio, export de dataset). Un seul e-mail récapitulatif quotidien (07:00 par défaut, Gmail). Planning notes + tâches. Installeur pour d'autres postes. |
| 0.3 | Nom de l'application : **ai-note**. Modèle LLM choisi par banc d'essai pendant M2. Analyse IA en français par défaut, langue choisie dans l'assistant de premier lancement. Le projet sélectionné dans le widget reste actif d'une note à l'autre. Dépôt GitHub public pour le code et les mises à jour. |
| 0.4 | Projet par défaut nommé **ai-note**. Licence du dépôt public : **MIT**. |
| 0.5 | Application renommée **Mivory** (identifiants techniques : `mivory`). |

---

## 1. Vision et résumé

Mivory est une application de bureau Windows qui tourne en permanence en arrière-plan. Elle permet de **capturer une idée en une seconde**, par le raccourci `Ctrl+Alt+N` ou un clic sur un petit widget flottant, puis laisse l'IA faire le reste :

1. **Transcrire** la note vocale en texte (français, malgache ou anglais).
2. **Analyser** la note : sujet, résumé, catégorie, tâches à faire, priorités, échéances.
3. **Créer automatiquement** les tâches dans le projet de la note.

L'utilisateur garde toujours la main. Il peut réécouter, corriger et compléter chaque note, puis relancer l'analyse. Il peut modifier ou supprimer toute tâche créée par l'IA. Il suit son travail dans un planning (calendrier des notes et des tâches), des tableaux de bord et un kanban par projet. Chaque matin, un e-mail récapitulatif lui présente sa journée.

**Promesse produit :** « Je parle, l'application organise. »

---

## 2. Objectifs et non-objectifs

### 2.1 Objectifs

- O1. Capture d'une note en moins de 2 secondes après l'appui sur le raccourci, depuis n'importe quelle application.
- O2. Zéro perte de note : l'audio brut est enregistré sur disque avant tout traitement IA, et il est conservé en permanence.
- O3. Transformation automatique note → texte → analyse → tâches, sans action de l'utilisateur.
- O4. Organisation par projet : chaque projet a ses notes, son planning, ses tâches, son kanban, son tableau de bord.
- O5. Vue claire du travail du jour, général et par projet.
- O6. Un e-mail récapitulatif quotidien via SMTP (Gmail).
- O7. Fournisseur IA interchangeable par simple configuration, sans recompiler.
- O8. Constitution d'une base d'enregistrements audio de qualité (audio + transcription corrigée + langue), exportable.

### 2.2 Non-objectifs (version 1.0)

- Pas de version web, mobile ou macOS/Linux.
- Pas de collaboration multi-utilisateur ni de synchronisation entre postes.
- Pas de compte utilisateur ni de serveur backend propre à l'application.
- Pas d'intégration Jira, Notion, Slack en 1.0.
- Pas de saisie vocale en continu (« toujours à l'écoute ») : l'enregistrement démarre uniquement sur action explicite.
- La synchronisation Google Calendar / Outlook est prévue **après la 1.0** (voir section 15).

---

## 3. Utilisateur cible et cas d'usage

**Utilisateur principal :** le créateur de l'application, qui jongle entre plusieurs projets et parle en français, en malgache et en anglais (parfois mélangés dans une même note). L'application doit aussi s'installer proprement sur d'autres postes Windows.

| # | Cas d'usage |
|---|---|
| CU1 | En plein codage, l'utilisateur appuie sur `Ctrl+Alt+N`, dit « penser à ajouter la pagination sur l'API clients avant vendredi », puis appuie de nouveau sur `Ctrl+Alt+N`. La note part dans le projet sélectionné dans le widget (ou dans le projet par défaut). Une tâche est créée automatiquement. |
| CU2 | L'utilisateur clique sur le widget, choisit le projet « Site perso », tape une note texte. |
| CU3 | Le matin à 07:00, l'utilisateur reçoit sur Gmail un e-mail avec ses tâches du jour, ses tâches en retard, les échéances proches et les notes de la veille. |
| CU4 | L'utilisateur ouvre le planning d'un projet, clique sur un jour, réécoute une note de la semaine passée et complète le texte. |
| CU5 | Une tâche créée par l'IA est mal formulée : l'utilisateur la corrige dans le kanban, ou la supprime. |
| CU6 | L'utilisateur déplace une tâche de « À faire » à « En cours » dans le kanban. |
| CU7 | L'utilisateur exporte toutes ses notes vocales en malgache avec leur transcription corrigée, pour constituer un dataset. |

---

## 4. Glossaire

| Terme | Définition |
|---|---|
| **Note** | Unité de capture. Contient un audio (pour une note vocale), une transcription, un texte rédigé (éditable) et une analyse IA. Appartient toujours à un projet. |
| **Note vocale** | Note créée par enregistrement micro. |
| **Note texte** | Note tapée au clavier, sans audio. |
| **Transcription** | Texte brut produit par l'IA de reconnaissance vocale (STT). Jamais modifié après création. |
| **Rédaction** | Texte final de la note, initialisé avec la transcription, modifiable par l'utilisateur. |
| **Analyse** | Résultat de l'IA de compréhension (LLM) : titre, résumé, catégorie, sujets, tâches. |
| **Projet** | Conteneur de notes et de tâches. |
| **Projet par défaut** | Projet créé à l'installation (nom par défaut : « Mivory »). Il reçoit toute note capturée sans changement de projet dans le widget. Il est renommable mais pas supprimable. |
| **Projet sélectionné** | Projet choisi dans le widget. Il reste sélectionné pour les captures suivantes jusqu'à un nouveau changement, y compris après un redémarrage de l'application. |
| **Tâche** | Action à faire. Origine : `ai` (extraite d'une note) ou `manual` (créée par l'utilisateur). |
| **Widget** | Petite fenêtre flottante, toujours visible, placée par défaut en bas à gauche de l'écran. |
| **Planning** | Vue calendrier d'un projet : notes (quand, quoi) et tâches (échéances, dates planifiées). |
| **Fournisseur IA** | Service qui exécute un modèle (Hugging Face, OpenAI, Ollama…). Décrit par une configuration, pas par du code spécifique. |
| **Profil IA** | Combinaison fournisseur + modèle + paramètres pour une étape (STT ou LLM). |
| **Feature flag** | Interrupteur qui active ou désactive une fonctionnalité sans recompiler. |
| **Récapitulatif quotidien** | L'unique e-mail envoyé chaque jour à l'heure configurée. |

---

## 5. Fonctionnalités à implémenter

Priorité : **P0** = socle indispensable, **P1** = requis pour la 1.0, **P2** = après la 1.0. Le périmètre de livraison est **P0 + P1**.

### 5.1 Fonctionnement en arrière-plan (module `Core`)

| ID | Fonctionnalité | Priorité |
|---|---|---|
| F-CORE-01 | L'application démarre avec Windows, réduite (option activée par défaut, désactivable). | P0 |
| F-CORE-02 | Fermer la fenêtre principale ne quitte pas l'application : elle reste dans la zone de notification (system tray). | P0 |
| F-CORE-03 | Menu du system tray : Ouvrir, Démarrer/Arrêter une note vocale, Nouvelle note texte, Afficher/Masquer le widget, Paramètres, Quitter. | P0 |
| F-CORE-04 | Une seule instance à la fois. Un second lancement ouvre la fenêtre existante. | P0 |
| F-CORE-05 | Consommation au repos : < 150 Mo de RAM, ~0 % CPU. | P1 |

### 5.2 Widget flottant (module `Widget`)

| ID | Fonctionnalité | Priorité |
|---|---|---|
| F-WID-01 | Fenêtre sans bordure, toujours au premier plan, absente de la barre des tâches. Position par défaut : bas à gauche, au-dessus de la barre des tâches. | P0 |
| F-WID-02 | Déplaçable par glisser-déposer. La position est mémorisée par écran (multi-écrans). Commande « Réinitialiser la position ». | P0 |
| F-WID-03 | Mode réduit (pastille ronde ~48 px) et mode étendu (panneau ~320 × 400 px). | P0 |
| F-WID-04 | Boutons : Enregistrer (vocal), Note texte, **sélecteur de projet** (affiche le projet de destination en permanence), ouvrir l'application. | P0 |
| F-WID-05 | Indicateur d'état IA : en file, transcription, analyse, terminé, erreur. | P1 |
| F-WID-06 | Aperçu des 3 prochaines tâches du jour. | P1 |
| F-WID-07 | Opacité réglable et masquage automatique en plein écran (jeux, présentations). | P1 |
| F-WID-08 | Ancrage magnétique aux bords et coins de l'écran. | P2 |

### 5.3 Indicateur d'enregistrement (module `Capture`, exigence forte)

L'utilisateur doit savoir **à tout moment et sans ambiguïté** si le micro enregistre.

| ID | Fonctionnalité | Priorité |
|---|---|---|
| F-REC-01 | Widget en enregistrement : fond rouge, point rouge pulsant, texte « REC », chronomètre, VU-mètre, nom du projet de destination. Le widget passe automatiquement en mode étendu s'il était réduit (réglable). | P0 |
| F-REC-02 | Widget au repos : couleur neutre, icône micro barrée ou grise. Aucune confusion possible avec l'état « REC ». | P0 |
| F-REC-03 | Icône du system tray rouge pendant l'enregistrement, avec info-bulle « Enregistrement en cours — 00:42 ». | P0 |
| F-REC-04 | Son court au démarrage et à l'arrêt (sons distincts, désactivables). | P0 |
| F-REC-05 | Si le widget est masqué : bandeau rouge discret en haut de l'écran pendant l'enregistrement (réglable). | P1 |
| F-REC-06 | Toast « Note enregistrée dans <Projet> » à l'arrêt, avec bouton « Changer de projet ». | P0 |
| F-REC-07 | Alerte visuelle à 30 s de la durée maximale, puis arrêt et sauvegarde automatiques. | P0 |

### 5.4 Prise de note (module `Capture`)

| ID | Fonctionnalité | Priorité |
|---|---|---|
| F-CAP-01 | Raccourci global **bascule** pour la note vocale : un appui démarre, le même appui arrête. Défaut : `Ctrl+Alt+N`. | P0 |
| F-CAP-02 | Raccourci global pour la note texte rapide. Défaut : `Ctrl+Alt+T`. | P0 |
| F-CAP-03 | Tous les raccourcis sont modifiables dans les paramètres (enregistreur de touches, détection de conflit, prise en compte immédiate sans redémarrage). | P0 |
| F-CAP-04 | `Échap` annule l'enregistrement en cours (après confirmation si > 10 s). | P0 |
| F-CAP-05 | **Projet de destination** = projet sélectionné dans le widget. Sans changement, c'est le projet par défaut. **Le projet sélectionné reste actif** pour les notes suivantes et après un redémarrage. Paramètre optionnel : « Revenir au projet par défaut après chaque note » (désactivé par défaut). Si le projet sélectionné est archivé ou supprimé, retour automatique au projet par défaut. | P0 |
| F-CAP-06 | Changement de projet en cours d'enregistrement : touches `1`–`9` pour les projets favoris, ou clic dans le widget. | P1 |
| F-CAP-07 | Sélection du micro dans les paramètres, test de niveau. | P0 |
| F-CAP-08 | Durée maximale d'une note vocale configurable (défaut : 15 min). | P0 |
| F-CAP-09 | Sauvegarde immédiate et progressive de l'audio sur disque (écriture par blocs) pour survivre à un crash. | P0 |
| F-CAP-10 | Langue de la note : détection automatique (défaut) ou forcée depuis le widget (FR / MG / EN). | P0 |
| F-CAP-11 | Note texte : fenêtre légère centrée, sélecteur de projet, `Ctrl+Entrée` pour valider, `Échap` pour fermer. Elle passe aussi par l'analyse LLM. | P0 |
| F-CAP-12 | Ajout d'une capture d'écran ou d'un fichier joint à une note. | P2 |

### 5.5 Pipeline IA (module `AI`)

| ID | Fonctionnalité | Priorité |
|---|---|---|
| F-AI-01 | **Étape 1 — Transcription (STT)** : audio → texte. Langues : français, malgache, anglais, y compris notes mixtes. | P0 |
| F-AI-02 | **Étape 2 — Analyse (LLM)** : texte → JSON structuré (section 9.4). | P0 |
| F-AI-03 | **Création automatique des tâches** issues de l'analyse, statut `À faire`, marquées « IA ». Contrôlé par le flag `tasks.auto_accept` (activé par défaut). Si désactivé : statut `Proposée`. | P0 |
| F-AI-04 | Traitement asynchrone via une file persistante. Une note reste consultable et éditable même si l'IA échoue. | P0 |
| F-AI-05 | Réessai automatique (3 fois, délai exponentiel), puis statut « Erreur » avec bouton « Relancer ». | P0 |
| F-AI-06 | Hors-ligne : les notes sont mises en file et traitées au retour de la connexion. | P0 |
| F-AI-07 | Bouton « Ré-analyser » après modification de la rédaction. Les tâches IA de la note non modifiées par l'utilisateur sont remplacées. Les tâches modifiées ou déplacées par l'utilisateur sont conservées. | P0 |
| F-AI-08 | **Couche fournisseurs générique** (section 9.1) : fournisseur, modèle, URL, clé et paramètres définis par configuration. Changer de fournisseur ou de modèle ne demande aucune modification de code. | P0 |
| F-AI-09 | Fournisseur par défaut : **Hugging Face Inference Providers** (STT et LLM). | P0 |
| F-AI-10 | Adaptateurs livrés : Hugging Face (ASR + chat), API compatible OpenAI (couvre OpenAI, Groq, Mistral, OpenRouter, Ollama, LM Studio…), Anthropic. | P1 |
| F-AI-11 | Bouton « Tester » par profil IA (envoi d'un petit audio ou texte de test, affichage du temps de réponse et du résultat). | P0 |
| F-AI-12 | Prompts stockés dans des fichiers modèles éditables (`prompts/*.md`), versionnés, avec bouton « Restaurer le prompt d'origine ». | P1 |
| F-AI-13 | Contexte fourni au LLM : date et fuseau horaire, nom et description du projet, tâches ouvertes du projet (pour éviter les doublons). | P1 |
| F-AI-14 | Dictionnaire personnel (noms propres, jargon, termes malgaches) injecté dans le STT (prompt initial) et dans le LLM. | P1 |
| F-AI-15 | Profil de secours : si le profil principal échoue, utiliser un profil secondaire (ex. autre modèle). | P1 |
| F-AI-16 | Suivi de la consommation (requêtes, minutes audio, tokens) par mois. | P2 |
| F-AI-17 | STT local optionnel (whisper.cpp) comme fournisseur supplémentaire. | P2 |

### 5.6 Notes (module `Notes`)

| ID | Fonctionnalité | Priorité |
|---|---|---|
| F-NOTE-01 | Fiche note avec 4 blocs : **Écoute** (lecteur audio), **Transcription** (lecture seule), **Rédaction** (éditeur Markdown), **Analyse IA** (résumé, catégorie, sujets, tâches créées). | P0 |
| F-NOTE-02 | Lecteur audio : lecture/pause, vitesse 0,75×–2×, forme d'onde, barre de progression. | P0 |
| F-NOTE-03 | Édition de la rédaction avec sauvegarde automatique. | P0 |
| F-NOTE-04 | Historique des versions de la rédaction, restauration d'une version. | P1 |
| F-NOTE-05 | Déplacer une note vers un autre projet (ses tâches suivent, avec confirmation). | P0 |
| F-NOTE-06 | Recherche plein texte sur toutes les notes (titre, rédaction, transcription, sujets). | P1 |
| F-NOTE-07 | Filtres : projet, date, langue, catégorie, sujet, type (vocal/texte), statut IA. | P1 |
| F-NOTE-08 | Archiver, supprimer (corbeille 30 jours). La suppression d'une note vocale ne supprime l'audio qu'au vidage de la corbeille. | P0 |
| F-NOTE-09 | Export d'une note ou d'un projet en Markdown (avec lien vers l'audio). | P1 |
| F-NOTE-10 | Clic sur un segment de la transcription = saut dans l'audio. | P2 |

### 5.7 Bibliothèque audio (module `AudioLibrary`)

L'audio est **toujours conservé**. Objectif : une base d'enregistrements propre et réutilisable.

| ID | Fonctionnalité | Priorité |
|---|---|---|
| F-AUD-01 | Format de stockage sans perte : **FLAC 16 kHz mono 16 bits** (~1 Mo/min). Pas de compression avec perte. | P0 |
| F-AUD-02 | Métadonnées par audio : durée, langue détectée, langue confirmée, micro utilisé, date, projet, empreinte SHA-256. | P0 |
| F-AUD-03 | Vue « Bibliothèque audio » : liste filtrable (langue, projet, durée, date), lecture, espace disque total. | P1 |
| F-AUD-04 | Marqueur « Transcription vérifiée » par note : l'utilisateur confirme que la rédaction correspond exactement à l'audio. | P1 |
| F-AUD-05 | **Export dataset** : dossier ou `.zip` avec fichiers audio + `metadata.csv` / `metadata.jsonl` (`file_name`, `transcription`, `language`, `verified`, `duration_ms`). Format compatible avec Hugging Face `datasets` (`audiofolder`). | P1 |
| F-AUD-06 | Vérification d'intégrité (fichier manquant ou corrompu) au démarrage et sur demande. | P1 |
| F-AUD-07 | Alerte si l'espace disque libre passe sous un seuil (défaut : 2 Go). | P1 |
| F-AUD-08 | Déplacement du dossier audio vers un autre disque, depuis les paramètres. | P1 |

### 5.8 Planning (module `Planning`)

| ID | Fonctionnalité | Priorité |
|---|---|---|
| F-PLAN-01 | Vue calendrier par projet : mois, semaine, jour. Affiche **les notes** (heure, titre, icône vocal/texte) **et les tâches** (échéances, dates planifiées). | P0 |
| F-PLAN-02 | Calques activables : Notes, Échéances, Tâches planifiées, Tâches terminées. | P0 |
| F-PLAN-03 | Vue liste chronologique (timeline) : heure, titre, résumé, langue, type. | P0 |
| F-PLAN-04 | Clic sur une note = fiche note. Clic sur une tâche = détail de la tâche. | P0 |
| F-PLAN-05 | Glisser une tâche sur un autre jour modifie sa date planifiée. | P1 |
| F-PLAN-06 | Planning global (tous projets), couleur par projet. | P1 |

### 5.9 Projets (module `Projects`)

| ID | Fonctionnalité | Priorité |
|---|---|---|
| F-PROJ-01 | Créer, renommer, archiver, supprimer un projet. Nom, couleur, icône, description. | P0 |
| F-PROJ-02 | Projet par défaut créé à l'installation, renommable, non supprimable, non archivable. | P0 |
| F-PROJ-03 | Supprimer un projet : ses notes et tâches vont dans la corbeille, ou sont déplacées vers un autre projet (choix de l'utilisateur). | P0 |
| F-PROJ-04 | Page projet avec onglets : Tableau de bord, Planning, Notes, Tâches (liste), Kanban, Paramètres du projet. | P0 |
| F-PROJ-05 | Projets favoris (jusqu'à 9, accessibles par `1`–`9` dans le widget). | P1 |
| F-PROJ-06 | Description et objectifs du projet transmis au LLM pour améliorer l'analyse. | P1 |

### 5.10 Gestion des tâches (module `Tasks`)

| ID | Fonctionnalité | Priorité |
|---|---|---|
| F-TASK-01 | Champs : titre, description, projet, statut, priorité (P1 urgent → P4 faible), échéance, date planifiée, durée estimée, tags, note source, sous-tâches, origine (`ai` / `manual`). | P0 |
| F-TASK-02 | Création manuelle (bouton, `Ctrl+Shift+N`, widget). | P0 |
| F-TASK-03 | Tâches IA créées automatiquement (F-AI-03), badge « IA », lien vers la note source et justification (`reasoning`). | P0 |
| F-TASK-04 | Bloc « Créées par l'IA récemment » dans le tableau de bord, avec annulation rapide (supprimer, modifier). | P0 |
| F-TASK-05 | Statuts par défaut : `Proposée`, `À faire`, `En cours`, `Bloquée`, `Terminée`, `Annulée`. La colonne `Proposée` est masquée quand `tasks.auto_accept` est activé et qu'elle est vide. | P0 |
| F-TASK-06 | Lien bidirectionnel tâche ↔ note source. | P0 |
| F-TASK-07 | Sous-tâches (checklist). | P1 |
| F-TASK-08 | Détection de doublons par le LLM : si une tâche similaire existe, elle n'est pas recréée, la note est liée à la tâche existante. | P1 |
| F-TASK-09 | Tâches récurrentes (quotidienne, hebdomadaire, mensuelle). | P2 |

### 5.11 Kanban (module `Kanban`)

| ID | Fonctionnalité | Priorité |
|---|---|---|
| F-KAN-01 | Tableau kanban par projet : une colonne par statut, glisser-déposer des cartes. | P0 |
| F-KAN-02 | Carte : titre, priorité (couleur), échéance, tags, badge « IA ». | P0 |
| F-KAN-03 | Colonnes par défaut = statuts de F-TASK-05. **Colonnes personnalisables par projet** : ajouter, renommer, réordonner, masquer. Chaque colonne est liée à un statut système (pour les tableaux de bord et l'e-mail). | P1 |
| F-KAN-04 | Filtres : priorité, tag, échéance, origine. Tri dans une colonne. | P1 |
| F-KAN-05 | Kanban global (tous projets), regroupement par projet (swimlanes). | P1 |
| F-KAN-06 | Limite WIP par colonne (avertissement visuel). | P2 |

### 5.12 Tableaux de bord (module `Dashboard`)

| ID | Fonctionnalité | Priorité |
|---|---|---|
| F-DASH-01 | **Tableau de bord général** : tâches du jour, tâches en retard, tâches créées par l'IA récemment, dernières notes, notes en erreur IA. | P0 |
| F-DASH-02 | **Tableau de bord projet** : mêmes blocs filtrés sur le projet, plus l'avancement (% de tâches terminées). | P0 |
| F-DASH-03 | **Vue « Ma journée »** : tâches dont l'échéance ou la date planifiée est aujourd'hui, plus les tâches en retard, triées par priorité. Ajout manuel d'une tâche à « aujourd'hui ». | P0 |
| F-DASH-04 | Navigation jour précédent/suivant, vue semaine. | P1 |
| F-DASH-05 | Statistiques : tâches terminées par semaine, notes par projet, minutes audio par langue. | P1 |
| F-DASH-06 | Suggestion IA « Plan de la journée » : ordre de traitement proposé. | P2 |

### 5.13 Notifications (module `Notify`)

| ID | Fonctionnalité | Priorité |
|---|---|---|
| F-NOTIF-01 | Notifications Windows natives (toast) : note enregistrée, analyse terminée (« 2 tâches créées »), erreur IA, échéance dans l'heure. | P0 |
| F-NOTIF-02 | Configuration SMTP avec préréglage **Gmail** : `smtp.gmail.com`, port `587`, STARTTLS, adresse Gmail, **mot de passe d'application**. Champs libres pour un autre fournisseur. Bouton « Envoyer un e-mail de test ». | P0 |
| F-NOTIF-03 | **Un seul e-mail par jour : le récapitulatif quotidien**, envoyé à l'heure configurée (défaut **07:00**, heure locale). Contenu en section 9.5. | P0 |
| F-NOTIF-04 | Choix des sections du récapitulatif et des projets inclus (par défaut : toutes les sections, tous les projets). | P1 |
| F-NOTIF-05 | Rattrapage : si le PC était éteint à l'heure prévue, l'e-mail part au prochain démarrage, une seule fois par jour, avant midi (réglable). | P0 |
| F-NOTIF-06 | Pas d'e-mail si le récapitulatif est vide (réglable). | P1 |
| F-NOTIF-07 | Bouton « Envoyer le récapitulatif maintenant » et aperçu HTML dans l'application. | P1 |
| F-NOTIF-08 | Journal des envois (succès/échec, message d'erreur SMTP). | P1 |
| F-NOTIF-09 | Mode « Ne pas déranger » pour les toasts (plage horaire). | P1 |

### 5.14 Paramètres et feature flags (module `Settings`)

| ID | Fonctionnalité | Priorité |
|---|---|---|
| F-SET-01 | **Système de paramètres typé** : chaque paramètre a une clé, un type, une valeur par défaut, une validation. Section 9.3. | P0 |
| F-SET-02 | Écran Paramètres par catégories : Général, Capture et raccourcis, Widget, IA, Langues, Audio, Notifications, Données, Avancé. | P0 |
| F-SET-03 | Raccourcis clavier modifiables, détection de conflit, application immédiate. | P0 |
| F-SET-04 | **Feature flags** : liste dans Paramètres → Avancé, avec description, état, bouton « Réinitialiser ». Exemples en section 9.3. | P0 |
| F-SET-05 | Arguments de ligne de commande au lancement (`--minimized`, `--no-widget`, `--data-dir`, `--log-level`, `--safe-mode`). | P1 |
| F-SET-06 | Export/import des paramètres en JSON (sans les secrets). | P1 |
| F-SET-07 | Clés API et mot de passe SMTP stockés dans le Gestionnaire d'identifiants Windows. | P0 |
| F-SET-08 | Langue de l'interface : français (défaut), anglais. Malgache en P2. Thème clair/sombre/système. | P1 |
| F-SET-09 | Sauvegarde et restauration (base + paramètres, audio en option) en `.zip`. Sauvegarde automatique quotidienne de la base. | P1 |
| F-SET-10 | Assistant de premier lancement (section 14.2). | P0 |

### 5.15 Installation et distribution (module `Distribution`)

| ID | Fonctionnalité | Priorité |
|---|---|---|
| F-DIST-01 | Installeur **NSIS** `mivory-setup-x.y.z.exe`, installation par utilisateur (sans droits administrateur). | P0 |
| F-DIST-02 | Installation automatique de WebView2 si absent (bootstrapper intégré). | P0 |
| F-DIST-03 | Désinstallation propre, avec choix « Conserver mes données » (coché par défaut). | P0 |
| F-DIST-04 | Données de chaque utilisateur Windows isolées dans son profil. | P0 |
| F-DIST-05 | Mise à jour : vérification d'une nouvelle version sur les **GitHub Releases du dépôt public** et installation en un clic, via `tauri-plugin-updater`. Les paquets sont signés par la clé Tauri. La clé privée reste dans les GitHub Secrets (`TAURI_SIGNING_PRIVATE_KEY`), jamais dans le dépôt. | P1 |
| F-DIST-08 | Publication automatique : un tag `vX.Y.Z` déclenche le build de l'installeur, la signature des paquets et la création de la GitHub Release avec `latest.json` (manifeste de l'updater). | P1 |
| F-DIST-06 | Version portable `.zip` (données dans le dossier de l'application). | P2 |
| F-DIST-07 | Signature Authenticode de l'exécutable pour supprimer l'avertissement SmartScreen. | P2 |

---

## 6. Parcours utilisateur principal

```mermaid
sequenceDiagram
    actor U as Utilisateur
    participant W as Widget / Raccourci
    participant A as Enregistreur audio
    participant DB as Base SQLite
    participant Q as File de jobs
    participant S as Profil STT (HF)
    participant L as Profil LLM (HF)

    U->>W: Ctrl+Alt+N
    W->>A: start() — widget rouge "REC", tray rouge, son
    U->>W: Ctrl+Alt+N
    A->>DB: Note créée dans le projet sélectionné (statut: saved) + FLAC
    W-->>U: toast "Note enregistrée dans <Projet>"
    DB->>Q: job transcription
    Q->>S: audio + langue + dictionnaire
    S-->>DB: transcription + rédaction initiale (statut: transcribed)
    DB->>Q: job analyse
    Q->>L: rédaction + contexte projet
    L-->>DB: JSON validé → analyse + tâches "À faire" (statut: analyzed)
    DB-->>U: toast "Note analysée : 2 tâches créées"
```

Statuts d'une note : `recording` → `saved` → `transcribing` → `transcribed` → `analyzing` → `analyzed`, ou `error_stt` / `error_llm`. Une note texte part directement de `transcribed`.

---

## 7. Technologies

| Couche | Technologie | Raison |
|---|---|---|
| Framework desktop | **Tauri 2** (Rust + WebView2) | Installeur léger (~10 Mo), faible RAM au repos pour une application qui tourne 24 h/24. Plugins officiels : tray, global shortcut, autostart, notification, single instance, updater. |
| Backend | **Rust** (stable, édition 2021+), runtime **tokio** | Audio, file de jobs, SMTP, DB, appels IA. |
| Frontend | **React 19 + TypeScript + Vite** | Écosystème riche (calendrier, kanban, éditeur). |
| UI | **Tailwind CSS + shadcn/ui** (Radix) | Composants accessibles, thème clair/sombre. |
| État frontend | **Zustand** (état UI) + **TanStack Query** (données backend) | Cache et invalidation simples. |
| Kanban | **dnd-kit** | Glisser-déposer accessible. |
| Calendrier | **FullCalendar** (React) | Vues mois/semaine/jour/liste, glisser-déposer. |
| Éditeur | **TipTap** (Markdown) | Édition riche, export Markdown. |
| Forme d'onde audio | **wavesurfer.js** | Lecteur avec forme d'onde. |
| i18n | **i18next** | Interface FR/EN. |
| Base de données | **SQLite** via **sqlx**, migrations versionnées, mode WAL, **FTS5** | Local, fiable, sans configuration. |
| Capture audio | **cpal** + rééchantillonnage **rubato** (16 kHz mono) + encodage **flacenc** | Accès micro bas niveau, stockage sans perte. |
| Client HTTP IA | **reqwest** (rustls) + **serde** / **schemars** / **jsonschema** | Appels génériques, validation du JSON de sortie. |
| IA par défaut | **Hugging Face Inference Providers** : ASR (ex. `openai/whisper-large-v3`) et chat completions compatible OpenAI (`https://router.huggingface.co/v1`) | Choix utilisateur. Un seul jeton `hf_…` pour STT et LLM. |
| SMTP | **lettre** (STARTTLS / TLS) | Client SMTP mature, compatible Gmail. |
| E-mail HTML | **maud** ou **askama** (gabarits) + **css-inline** | E-mail lisible dans Gmail. |
| Planificateur | **tokio-cron-scheduler** | Récapitulatif quotidien, échéances, réessais. |
| Secrets | **keyring** (Gestionnaire d'identifiants Windows) | Aucun secret en clair. |
| Logs | **tracing** + **tracing-appender** (rotation quotidienne, 14 jours) | Diagnostic. |
| Installeur / mises à jour | Bundler Tauri (**NSIS**), **tauri-plugin-updater**, GitHub Releases | Distribution sur d'autres postes. |
| CI | **GitHub Actions** (`windows-latest`) : lint, tests, build de l'installeur | Builds reproductibles. |
| Tests | `cargo test`, **wiremock** (simulation des API IA et SMTP), **Vitest** + Testing Library, **WebdriverIO** + `tauri-driver` pour l'E2E | Couverture backend, UI, parcours. |

---

## 8. Architecture de l'application

### 8.1 Vue d'ensemble

```mermaid
flowchart TB
    subgraph UI["Frontend (WebView2 — React/TS)"]
        MW[Fenêtre principale<br/>Dashboard, Projets, Planning, Kanban, Audio, Paramètres]
        WW[Fenêtre Widget<br/>always-on-top]
        QN[Fenêtre Note texte]
        RB[Bandeau REC]
    end

    subgraph CORE["Backend Rust (processus Tauri unique)"]
        CMD[Commandes Tauri<br/>API IPC typée]
        EVT[Bus d'événements]
        CFG[Service Paramètres<br/>+ Feature flags]
        HK[Raccourcis globaux]
        TRAY[System tray]
        REC[Enregistreur audio]
        JOB[File de jobs persistante]
        AIR[Registre IA<br/>profils → adaptateurs]
        SVC[Services métier<br/>Projets, Notes, Tâches, Audio]
        SCH[Planificateur]
        DIG[Générateur du récapitulatif]
        MAIL[Service SMTP]
        REPO[Repositories sqlx]
        SEC[Coffre secrets]
    end

    subgraph EXT["Externe"]
        DB[(SQLite + FTS5)]
        FS[(Audio FLAC)]
        HF[Hugging Face<br/>Inference Providers]
        OAI[Autre API<br/>compatible OpenAI]
        GMAIL[smtp.gmail.com]
    end

    MW & WW & QN & RB <-->|invoke / events| CMD
    CMD --> SVC & REC & CFG
    CFG --> HK & AIR & SCH
    EVT --> MW & WW & RB
    HK & TRAY --> REC
    REC --> FS
    REC --> SVC
    SVC --> REPO --> DB
    SVC --> JOB --> AIR
    AIR --> HF & OAI
    AIR & MAIL --> SEC
    SCH --> DIG --> REPO
    DIG --> MAIL --> GMAIL
    JOB --> EVT
```

### 8.2 Principes

- **Backend = source de vérité.** Logique métier, DB, audio, IA, SMTP en Rust. Le frontend affiche et envoie des commandes.
- **IPC** : commandes Tauri (`invoke`) pour les requêtes, événements (`emit`) pour le temps réel (état d'enregistrement, progression IA, nouvelle tâche). Types partagés générés depuis Rust vers TypeScript (**specta** / **tauri-specta**).
- **Plusieurs fenêtres, un seul processus** : principale, widget, note texte, bandeau REC.
- **Couches** : `commands` (IPC) → `services` (métier) → `repositories` (DB) / `ai` / `audio` / `mail`.
- **IA découplée** : le pipeline appelle `SttProvider` et `LlmProvider`. Le registre IA construit l'adaptateur à partir du profil configuré. Aucun nom de fournisseur dans la logique métier.
- **Paramètres centralisés** : tout comportement réglable passe par le service Paramètres. Les modules s'abonnent aux changements (ex. nouveau raccourci appliqué immédiatement).
- **File de jobs persistante** (table `jobs`) : survit au redémarrage, gère réessais et hors-ligne.
- **Local-first** : toutes les données restent sur le poste. Seuls l'audio (STT) et le texte (LLM) partent vers le fournisseur IA configuré. L'e-mail part vers Gmail.

### 8.3 Stockage des données

| Donnée | Emplacement |
|---|---|
| Base SQLite | `%APPDATA%\mivory\data\mivory.db` |
| Sauvegardes automatiques | `%APPDATA%\mivory\backups\` (7 dernières) |
| Audio | `%APPDATA%\mivory\audio\YYYY\MM\<note_id>.flac` (dossier déplaçable) |
| Prompts personnalisés | `%APPDATA%\mivory\prompts\` |
| Logs | `%LOCALAPPDATA%\mivory\logs\` |
| Paramètres et flags | tables `settings`, `feature_flags` |
| Secrets | Gestionnaire d'identifiants Windows (service `mivory`) |

---

## 9. Conception détaillée

### 9.1 Couche IA générique

```rust
#[async_trait]
pub trait SttProvider: Send + Sync {
    async fn transcribe(&self, req: SttRequest) -> Result<Transcript, AiError>;
}

#[async_trait]
pub trait LlmProvider: Send + Sync {
    async fn complete_json(&self, req: LlmRequest, schema: &JsonSchema) -> Result<serde_json::Value, AiError>;
}
```

**Adaptateurs** (un fichier par type, ajout d'un nouveau type sans toucher au pipeline) :

| `kind` | Rôle | Endpoint type |
|---|---|---|
| `hf_asr` | STT Hugging Face | `POST https://router.huggingface.co/hf-inference/models/{model}` (corps = audio) |
| `openai_compatible_chat` | LLM (HF router, OpenAI, Groq, Mistral, OpenRouter, Ollama, LM Studio) | `POST {base_url}/chat/completions` |
| `openai_compatible_stt` | STT (OpenAI, Groq…) | `POST {base_url}/audio/transcriptions` |
| `anthropic` | LLM Claude | `POST https://api.anthropic.com/v1/messages` |
| `whisper_local` | STT local (P2) | whisper.cpp |

**Profil IA** (stocké dans `ai_profiles`, éditable dans l'interface) :

```json
{
  "id": "llm-default",
  "step": "llm",
  "kind": "openai_compatible_chat",
  "base_url": "https://router.huggingface.co/v1",
  "model": "<à définir par le banc d'essai de M2 (section 9.7)>",
  "secret_ref": "hf_token",
  "params": { "temperature": 0.2, "max_tokens": 2000, "timeout_s": 60, "json_mode": true },
  "fallback_profile_id": "llm-backup"
}
```

```json
{
  "id": "stt-default",
  "step": "stt",
  "kind": "hf_asr",
  "model": "openai/whisper-large-v3",
  "secret_ref": "hf_token",
  "params": { "timeout_s": 120, "return_timestamps": true, "language": "auto" }
}
```

Règles :
- Le **modèle est une chaîne libre** : l'utilisateur colle n'importe quel identifiant du Hub (y compris un modèle Whisper fine-tuné pour le malgache).
- Un **profil STT par langue** est possible (ex. modèle spécialisé malgache quand la langue forcée est `mg`).
- Si le modèle ne gère pas le mode JSON natif, l'adaptateur ajoute les consignes JSON au prompt et valide la réponse avec le schéma.
- Audio > 30 s : découpage en segments de 30 s avec chevauchement de 1 s, puis assemblage, si le fournisseur l'exige.

### 9.2 Langues

| Point | Règle |
|---|---|
| Langues des notes | Français (`fr`), malgache (`mg`), anglais (`en`), et notes mixtes. |
| Détection | Automatique par le STT, ou forcée depuis le widget. La langue retenue est stockée sur la note. |
| Langue de l'analyse | **Français par défaut.** Choisie dans l'assistant de premier lancement (`fr`, `en`, `mg` ou `same_as_note`), modifiable ensuite dans les paramètres (`ai.analysis_language`). Titres de tâches, résumés et catégories suivent ce paramètre, quelle que soit la langue de la note. |
| Interface | Français (défaut), anglais. Malgache en P2. |
| Recherche | FTS5 avec tokenizer `unicode61 remove_diacritics 2`. |

### 9.3 Paramètres et feature flags

**Paramètres** : table `settings(key TEXT PK, value JSON, updated_at)`. Le schéma (type, défaut, validation, catégorie, libellé) est déclaré dans le code Rust, exporté vers le frontend. Seules les valeurs modifiées sont stockées. Ordre de priorité : argument de ligne de commande > valeur utilisateur > valeur par défaut.

| Clé | Type | Défaut |
|---|---|---|
| `hotkey.voice_toggle` | raccourci | `Ctrl+Alt+N` |
| `hotkey.text_note` | raccourci | `Ctrl+Alt+T` |
| `hotkey.toggle_widget` | raccourci | `Ctrl+Alt+W` |
| `hotkey.open_app` | raccourci | `Ctrl+Alt+P` |
| `capture.max_duration_min` | entier | `15` |
| `capture.reset_project_after_note` | booléen | `false` |
| `capture.sounds` | booléen | `true` |
| `capture.forced_language` | `auto` \| `fr` \| `mg` \| `en` | `auto` |
| `widget.position` | objet par écran | bas à gauche |
| `widget.opacity` | 0.3–1.0 | `1.0` |
| `ai.stt_profile` / `ai.llm_profile` | id de profil | `stt-default` / `llm-default` |
| `ai.analysis_language` | texte | `fr` |
| `audio.dir` | chemin | `%APPDATA%\mivory\audio` |
| `audio.low_disk_threshold_gb` | entier | `2` |
| `digest.time` | heure | `07:00` |
| `digest.recipient` | e-mail | adresse Gmail configurée |
| `digest.sections` | liste | toutes |
| `digest.skip_if_empty` | booléen | `true` |
| `app.autostart` | booléen | `true` |
| `app.ui_language` | `fr` \| `en` | `fr` |
| `app.theme` | `system` \| `light` \| `dark` | `system` |

**Feature flags** : table `feature_flags(key TEXT PK, enabled BOOL, updated_at)`. Déclarés dans le code avec description et valeur par défaut.

| Flag | Défaut | Effet |
|---|---|---|
| `tasks.auto_accept` | `true` | Tâches IA créées en `À faire` (sinon `Proposée`). |
| `tasks.dedupe` | `true` | Détection des doublons avant création. |
| `ai.fallback_enabled` | `true` | Utilise le profil de secours en cas d'échec. |
| `widget.rec_banner` | `true` | Bandeau rouge si le widget est masqué pendant l'enregistrement. |
| `widget.auto_hide_fullscreen` | `true` | Masque le widget en plein écran. |
| `digest.enabled` | `true` | Envoi du récapitulatif quotidien. |
| `notifications.toasts` | `true` | Notifications Windows. |
| `audio.integrity_check_on_start` | `true` | Vérification des fichiers audio au démarrage. |
| `experimental.day_plan` | `false` | Suggestion IA « Plan de la journée » (P2). |
| `experimental.local_whisper` | `false` | STT local (P2). |

### 9.4 Contrats IA

**STT — sortie normalisée** (quel que soit le fournisseur) :

```json
{ "text": "…", "language": "mg", "segments": [{ "start_ms": 0, "end_ms": 2400, "text": "…" }] }
```

**LLM — entrée** : rédaction, langue de la note, date/heure et fuseau, nom et description du projet, tâches ouvertes du projet (id + titre), dictionnaire personnel, langue d'analyse.

**LLM — sortie** (validée par schéma JSON côté Rust) :

```json
{
  "title": "Pagination de l'API clients",
  "summary": "Ajouter la pagination sur l'endpoint /clients avant vendredi.",
  "category": "tâche | idée | réunion | rappel | question | journal | autre",
  "topics": ["API", "backend"],
  "tasks": [
    {
      "title": "Ajouter la pagination sur GET /clients",
      "description": "Paramètres page/limit, réponse avec total.",
      "priority": 2,
      "due_date": "2026-10-23",
      "planned_date": null,
      "estimate_min": 90,
      "duplicate_of_task_id": null,
      "reasoning": "Échéance explicite « avant vendredi »."
    }
  ],
  "open_questions": ["Quelle taille de page par défaut ?"]
}
```

Règles :
- Dates relatives (« demain », « vendredi », « rahampitso ») résolues en dates absolues.
- Pas de tâche sans action explicite ou implicite claire dans la note. Note sans action = `tasks` vide.
- `duplicate_of_task_id` renseigné : aucune tâche créée, la note est liée à la tâche existante.
- JSON invalide : un nouvel essai avec le message d'erreur de validation, puis profil de secours, puis `error_llm`.

### 9.5 Récapitulatif quotidien (e-mail)

- **Objet** : `Mivory — Ta journée du mardi 21 octobre 2026 (5 tâches)`
- **Format** : HTML compatible Gmail + version texte brut.
- **Sections** (dans l'ordre, chacune masquée si vide) :
  1. Tâches en retard (par priorité).
  2. Tâches du jour (échéance ou date planifiée = aujourd'hui), par projet et priorité.
  3. Échéances des 7 prochains jours.
  4. Tâches créées par l'IA depuis le dernier récapitulatif.
  5. Notes capturées la veille (titre, projet, résumé d'une ligne).
  6. Notes en erreur IA à relancer.
  7. Statistiques de la veille : tâches terminées, notes capturées.
- **Envoi** : planificateur à `digest.time`. Garde `last_digest_date` pour un seul envoi par jour. Rattrapage au démarrage (F-NOTIF-05). Trois réessais en cas d'échec SMTP, puis toast d'erreur.
- **Gmail** : nécessite la validation en deux étapes du compte Google et un **mot de passe d'application** (16 caractères). Le mot de passe normal du compte ne fonctionne pas.

### 9.6 Schéma de la base (principales tables)

```mermaid
erDiagram
    PROJECT ||--o{ NOTE : contient
    PROJECT ||--o{ TASK : contient
    PROJECT ||--o{ KANBAN_COLUMN : definit
    NOTE ||--o| NOTE_ANALYSIS : a
    NOTE ||--o| AUDIO_FILE : a
    NOTE ||--o{ NOTE_VERSION : historise
    NOTE }o--o{ TASK : "génère / référence"
    TASK ||--o{ SUBTASK : contient
    TASK }o--o{ TAG : porte

    PROJECT {
        uuid id PK
        text name
        text color
        text icon
        text description
        bool is_default
        bool is_favorite
        bool is_archived
        datetime created_at
    }
    NOTE {
        uuid id PK
        uuid project_id FK
        text kind "voice|text"
        text status
        text title
        text transcript
        text content_md
        text language
        bool transcript_verified
        datetime captured_at
        datetime updated_at
        datetime deleted_at
    }
    AUDIO_FILE {
        uuid note_id PK
        text path
        int duration_ms
        int sample_rate
        text codec "flac"
        text sha256
        text input_device
        int size_bytes
    }
    NOTE_ANALYSIS {
        uuid note_id PK
        text summary
        text category
        json topics
        json raw_json
        text profile_id
        text model
        datetime created_at
    }
    TASK {
        uuid id PK
        uuid project_id FK
        uuid source_note_id FK
        text title
        text description
        text status
        uuid column_id FK
        int priority "1-4"
        date due_date
        date planned_date
        int estimate_min
        text origin "ai|manual"
        bool user_edited
        real position
        datetime completed_at
        datetime deleted_at
    }
    KANBAN_COLUMN {
        uuid id PK
        uuid project_id FK
        text name
        text status_key
        int position
        bool hidden
        int wip_limit
    }
```

Tables techniques : `jobs`, `settings`, `feature_flags`, `ai_profiles`, `digest_log`, `notes_fts` (FTS5), `schema_migrations`.

### 9.7 Choix du modèle LLM (banc d'essai, jalon M2)

Le modèle LLM n'est pas fixé. Il est choisi pendant M2 par un banc d'essai reproductible.

- **Jeu de test** : 30 notes réelles ou réalistes (10 FR, 10 MG, 5 EN, 5 mixtes), avec pour chacune le résultat attendu (tâches, dates, priorités).
- **Candidats** : 3 à 5 modèles instruct multilingues disponibles sur Hugging Face Inference Providers au moment de M2.
- **Critères** :

| Critère | Mesure | Poids |
|---|---|---|
| JSON valide du premier coup | % de réponses conformes au schéma | 25 % |
| Qualité d'extraction | tâches correctes, ni inventées ni oubliées | 30 % |
| Compréhension du malgache | score sur les notes MG et mixtes | 20 % |
| Dates relatives résolues correctement | % correct | 10 % |
| Latence | médiane et p95 | 10 % |
| Coût / quota | par 100 notes | 5 % |

- **Outil** : commande de développement `cargo run --bin llm-bench -- --profiles <ids>` qui produit un rapport Markdown.
- **Résultat** : le meilleur modèle devient `llm-default`, le second `llm-backup`. Le banc reste dans le dépôt pour réévaluer un nouveau modèle plus tard.

---

## 10. Structure de l'application

```text
mivory/
├─ LICENSE                          # MIT
├─ README.md
├─ PRD.md
├─ package.json
├─ vite.config.ts
├─ tsconfig.json
├─ tailwind.config.ts
├─ .github/workflows/ci.yml          # Lint, tests, build de l'installeur
├─ src/                              # Frontend React
│  ├─ windows/                       # Un point d'entrée par fenêtre
│  │  ├─ main/App.tsx
│  │  ├─ widget/WidgetApp.tsx
│  │  ├─ quick-note/QuickNoteApp.tsx
│  │  └─ rec-banner/RecBannerApp.tsx
│  ├─ features/
│  │  ├─ dashboard/                  # Général, projet, Ma journée
│  │  ├─ projects/
│  │  ├─ notes/                      # Fiche note, lecteur, éditeur
│  │  ├─ audio-library/              # Bibliothèque, export dataset
│  │  ├─ planning/                   # Calendrier, timeline
│  │  ├─ tasks/
│  │  ├─ kanban/
│  │  ├─ digest/                     # Aperçu de l'e-mail
│  │  ├─ settings/                   # Paramètres, flags, profils IA
│  │  └─ onboarding/                 # Assistant de premier lancement
│  ├─ components/ui/                 # shadcn/ui
│  ├─ lib/
│  │  ├─ bindings.ts                 # Généré par tauri-specta
│  │  ├─ events.ts
│  │  └─ dates.ts
│  ├─ stores/                        # Zustand
│  └─ i18n/{fr.json, en.json}
├─ desktop/                          # Backend Rust
│  ├─ Cargo.toml
│  ├─ tauri.conf.json                # Fenêtres, bundle NSIS, updater
│  ├─ capabilities/                  # Permissions par fenêtre
│  ├─ migrations/                    # 0001_init.sql, …
│  ├─ prompts/                       # Prompts par défaut (analysis.md, …)
│  ├─ templates/                     # Gabarits e-mail
│  ├─ icons/                         # Dont icône tray "rec" rouge
│  └─ src/
│     ├─ main.rs
│     ├─ lib.rs                      # Builder Tauri, plugins, setup
│     ├─ app_state.rs
│     ├─ cli.rs                      # Arguments de lancement
│     ├─ commands/                   # Couche IPC
│     ├─ services/
│     │  ├─ notes.rs  tasks.rs  projects.rs  audio_library.rs
│     │  ├─ pipeline.rs              # STT → LLM → tâches
│     │  └─ digest.rs                # Construction du récapitulatif
│     ├─ settings/
│     │  ├─ registry.rs              # Déclaration des paramètres
│     │  ├─ flags.rs                 # Déclaration des feature flags
│     │  └─ store.rs
│     ├─ ai/
│     │  ├─ mod.rs                   # Traits SttProvider / LlmProvider
│     │  ├─ registry.rs              # Profil → adaptateur
│     │  ├─ adapters/{hf_asr.rs, openai_compat.rs, anthropic.rs}
│     │  ├─ chunking.rs
│     │  └─ schema.rs                # Schéma JSON de l'analyse
│     ├─ audio/{recorder.rs, flac.rs, devices.rs}
│     ├─ mail/{smtp.rs, render.rs}
│     ├─ jobs/{queue.rs, worker.rs}
│     ├─ scheduler.rs
│     ├─ db/{pool.rs, repositories/}
│     ├─ system/{tray.rs, hotkeys.rs, autostart.rs, windows.rs}
│     ├─ secrets.rs
│     └─ error.rs
└─ tests/
   ├─ e2e/
   └─ fixtures/audio/{fr,mg,en,mixed}/
```

---

## 11. Exigences non fonctionnelles

| Domaine | Exigence |
|---|---|
| Performance | Début d'enregistrement < 300 ms après le raccourci. Indicateur REC visible < 100 ms. Ouverture de la fenêtre principale < 1 s. RAM au repos < 150 Mo. |
| Performance IA | Note de 30 s : transcription + analyse < 20 s (selon le fournisseur). |
| Fiabilité | Aucune perte d'audio, même en cas de crash. DB en mode WAL. Sauvegarde automatique quotidienne de la base (7 conservées). |
| Stockage | ~1 Mo par minute d'audio (FLAC). 30 min de notes par jour ≈ 11 Go par an. Alerte d'espace disque. |
| Sécurité | Secrets dans le Gestionnaire d'identifiants Windows. CSP stricte. Permissions Tauri minimales par fenêtre. HTTPS uniquement vers les fournisseurs IA. Aucune télémétrie. |
| Confidentialité | Écran « Où vont mes données » : audio → fournisseur STT, texte → fournisseur LLM, récapitulatif → Gmail. |
| Accessibilité | Navigation clavier complète, contrastes WCAG AA, libellés ARIA. L'état d'enregistrement n'est jamais signalé par la couleur seule (texte « REC » + son). |
| Compatibilité | Windows 10 22H2 et 11, x64. Multi-écrans, DPI 100 %–200 %. |
| Portabilité | Installation sur un autre poste sans droits administrateur. Restauration d'une sauvegarde d'un poste à l'autre. |
| Maintenabilité | Couverture de tests > 70 % sur les services Rust. Migrations testées. Ajout d'un adaptateur IA = un fichier + une entrée de registre. |

---

## 12. Limites : ce qu'il ne faut pas faire

| ID | Limite |
|---|---|
| L-01 | **Pas d'écoute permanente.** Le micro s'ouvre uniquement sur action explicite. L'état d'enregistrement est toujours visible (widget, tray, bandeau). |
| L-02 | **Pas d'enregistrement ambigu.** Jamais d'enregistrement sans indicateur visible. Jamais d'arrêt silencieux : l'arrêt est toujours signalé (son + toast). |
| L-03 | **La transcription originale n'est jamais modifiée.** Les corrections vont dans la rédaction. |
| L-04 | **L'IA n'écrase jamais une modification de l'utilisateur.** Une ré-analyse ne remplace que les tâches IA non modifiées (`user_edited = false`). |
| L-05 | **Pas de note sans projet.** Toute note appartient à un projet. Le projet par défaut ne peut pas être supprimé. |
| L-06 | **Pas de suppression silencieuse ni de purge automatique de l'audio.** Corbeille 30 jours. L'audio n'est supprimé qu'au vidage explicite de la corbeille. |
| L-07 | **Pas de secrets en clair** (fichiers, logs, base, export des paramètres). Les logs ne contiennent jamais le contenu des notes ni l'audio. |
| L-08 | **Pas de code spécifique à un fournisseur IA dans la logique métier.** Tout passe par les traits et les profils. |
| L-09 | **Raccourcis :** uniquement des combinaisons modificateurs + une touche (API Windows `RegisterHotKey`). Pas d'accords à plusieurs lettres ni de hook clavier global. Raccourcis réservés par Windows interdits. |
| L-10 | **Pas de dépendance réseau bloquante.** Capture, édition, kanban et planning fonctionnent hors-ligne. |
| L-11 | **Un seul e-mail automatique par jour**, uniquement vers le ou les destinataires configurés par l'utilisateur. Pas d'envoi vers des tiers. |
| L-12 | **Le widget ne vole jamais le focus** de l'application en cours, sauf ouverture explicite de la note texte. |
| L-13 | **Pas d'envoi de l'audio au LLM** : seul le texte part à l'étape d'analyse. |
| L-14 | **Pas de fonctionnalités hors périmètre en 1.0** : collaboration, synchro cloud, mobile, intégrations tierces, synchro d'agenda, suivi du temps. |
| L-15 | **Pas de droits administrateur requis** pour installer ou utiliser l'application. |

---

## 13. Risques et parades

| Risque | Impact | Parade |
|---|---|---|
| **Qualité de transcription en malgache** (langue peu représentée dans les modèles généralistes) | Texte et tâches erronés | Profil STT par langue (modèle fine-tuné malagasy du Hub si disponible), dictionnaire personnel, langue forcée depuis le widget, rédaction facile à corriger. La bibliothèque audio + transcriptions vérifiées permet de fine-tuner un modèle plus tard. |
| Notes mixtes FR/MG/EN | Détection de langue instable | Langue forcée possible, prompt LLM multilingue, profil LLM réglable. |
| Disponibilité / limites du palier gratuit Hugging Face | Traitements en attente | File persistante, réessais, profil de secours, affichage clair de l'erreur (429, 503). |
| Modèle LLM qui ne respecte pas le JSON | Analyse en erreur | Validation par schéma, nouvel essai avec l'erreur, profil de secours. |
| Tâches IA créées automatiquement mais fausses | Bruit dans le kanban | Badge « IA », bloc « Créées récemment » avec annulation rapide, flag `tasks.auto_accept` désactivable, détection de doublons. |
| Gmail refuse l'authentification | Pas de récapitulatif | Assistant pas à pas (validation en deux étapes + mot de passe d'application), e-mail de test, journal d'erreur. |
| PC éteint à 07:00 | E-mail manqué | Rattrapage au démarrage. |
| SmartScreen sur un `.exe` non signé | Avertissement à l'installation sur d'autres postes | Documenter « Informations complémentaires → Exécuter quand même ». Signature Authenticode en P2. |
| Volume audio croissant | Disque plein | FLAC, alerte de seuil, dossier audio déplaçable. |
| Conflit de raccourci avec une autre application | Raccourci inactif | Détection à l'enregistrement du raccourci, message clair. |

---

## 14. Mode d'emploi

### 14.1 Installation

1. Lancer `mivory-setup-x.y.z.exe`.
2. Si Windows affiche « Windows a protégé votre ordinateur » : cliquer sur **Informations complémentaires**, puis **Exécuter quand même**.
3. Suivre l'installeur. Aucun droit administrateur n'est demandé. WebView2 s'installe automatiquement si besoin.

### 14.2 Premier lancement (assistant)

1. **Langues** :
   1. Langue de l'interface : français (défaut) ou anglais.
   2. Langue de l'analyse IA (résumés, titres de tâches) : français (défaut), anglais, malgache ou « langue de la note ». Modifiable plus tard dans **Paramètres → Langues**.
2. **Micro** : choisir le micro, parler pour tester le niveau.
3. **IA** :
   1. Créer un jeton sur huggingface.co → Settings → Access Tokens (droit « Make calls to Inference Providers »).
   2. Coller le jeton `hf_…`.
   3. Garder les modèles proposés ou en saisir d'autres.
   4. Cliquer sur **Tester** pour la transcription et pour l'analyse.
4. **Raccourcis** : garder `Ctrl+Alt+N` (note vocale) et `Ctrl+Alt+T` (note texte), ou les changer.
5. **Projet par défaut** : garder le nom « Mivory » ou le renommer. Créer d'autres projets si besoin.
6. **E-mail** (facultatif, configurable plus tard) : voir 14.10.
7. Le widget apparaît en bas à gauche. L'icône Mivory apparaît dans la zone de notification.

### 14.3 Prendre une note vocale

1. Vérifier le projet affiché dans le widget. Sans changement, la note va dans le projet par défaut.
2. Appuyer sur `Ctrl+Alt+N`, ou cliquer sur le bouton micro du widget.
3. Vérifier l'état : widget **rouge** avec « REC » et chronomètre, icône rouge dans la zone de notification, son de démarrage.
4. Parler, en français, en malgache ou en anglais.
5. Appuyer de nouveau sur `Ctrl+Alt+N`, ou cliquer sur **Stop**. Le widget redevient neutre et un son d'arrêt retentit.
6. Un toast confirme : « Note enregistrée dans <Projet> ». Un second toast annonce la fin de l'analyse et le nombre de tâches créées.

Pour annuler un enregistrement : `Échap`.

### 14.4 Prendre une note texte

1. Appuyer sur `Ctrl+Alt+T`, ou cliquer sur l'icône crayon du widget.
2. Taper la note. Changer le projet si besoin.
3. Valider avec `Ctrl+Entrée`. Fermer sans enregistrer avec `Échap`.

### 14.5 Choisir le projet

- Avant la capture : choisir le projet dans le sélecteur du widget. Il reste sélectionné pour toutes les notes suivantes, même après un redémarrage, jusqu'au prochain changement.
- Pendant l'enregistrement : appuyer sur `1` à `9` pour un projet favori.
- Après la capture : cliquer sur **Changer de projet** dans le toast, ou ouvrir la note et cliquer sur **Déplacer**.

### 14.6 Régler le widget

- Glisser le widget pour le déplacer. La position est mémorisée.
- Clic sur la pastille : mode réduit ou étendu.
- Clic droit : masquer, réinitialiser la position, opacité.
- Pour le faire réapparaître : `Ctrl+Alt+W`, ou menu de la zone de notification → **Afficher le widget**.

### 14.7 Consulter le planning

1. Ouvrir l'application (`Ctrl+Alt+P` ou double-clic sur l'icône de la zone de notification).
2. Choisir un projet dans la barre latérale, puis l'onglet **Planning**. Pour tous les projets : menu **Planning global**.
3. Choisir **Mois**, **Semaine**, **Jour** ou **Liste**.
4. Activer ou désactiver les calques : Notes, Échéances, Tâches planifiées, Tâches terminées.
5. Cliquer sur une note pour l'ouvrir, ou glisser une tâche sur un autre jour pour la replanifier.

### 14.8 Écouter, relire et compléter une note

- **Écoute** : lire l'audio, changer la vitesse.
- **Transcription** : texte brut produit par l'IA (lecture seule).
- **Rédaction** : modifier le texte. La sauvegarde est automatique.
- **Analyse IA** : résumé, catégorie, sujets, tâches créées. Après modification de la rédaction, cliquer sur **Ré-analyser**.
- **Transcription vérifiée** : cocher la case quand la rédaction correspond exactement à l'audio. La note devient utilisable dans l'export dataset.

### 14.9 Gérer les tâches

- **Tâches créées par l'IA** : elles apparaissent directement en « À faire », avec le badge « IA ». Le bloc « Créées par l'IA récemment » du tableau de bord permet de les corriger ou de les supprimer vite.
- **Créer une tâche** : bouton **+ Tâche** dans un projet, ou `Ctrl+Shift+N` dans l'application.
- **Kanban** : onglet **Kanban** du projet. Glisser une carte pour changer son statut. Menu **⋯** d'une colonne pour la renommer, la déplacer ou la masquer. Bouton **+ Colonne** pour en ajouter une.
- **Ma journée** : menu **Ma journée**. Tâches du jour et tâches en retard, triées par priorité.

### 14.10 Configurer le récapitulatif quotidien (Gmail)

1. Sur le compte Google : activer la **validation en deux étapes**.
2. Sur myaccount.google.com → Sécurité → **Mots de passe des applications** : créer un mot de passe pour « Mivory ». Copier les 16 caractères.
3. Dans Mivory : **Paramètres → Notifications → E-mail**. Choisir le préréglage **Gmail**.
4. Saisir l'adresse Gmail et coller le mot de passe d'application.
5. Saisir le destinataire (par défaut : la même adresse).
6. Cliquer sur **Envoyer un e-mail de test**.
7. Choisir l'heure d'envoi (défaut : 07:00) et les sections à inclure.
8. Cliquer sur **Aperçu** pour voir le récapitulatif du jour, ou **Envoyer maintenant**.

### 14.11 Changer de fournisseur ou de modèle IA

1. Ouvrir **Paramètres → IA → Profils**.
2. Modifier le profil existant (champ **Modèle**), ou cliquer sur **+ Profil** et choisir le type (Hugging Face ASR, API compatible OpenAI, Anthropic).
3. Saisir l'URL, le modèle et la clé.
4. Cliquer sur **Tester**.
5. Choisir le profil actif pour la transcription et pour l'analyse. Le changement s'applique aux notes suivantes.

### 14.12 Paramètres avancés et feature flags

- **Paramètres → Avancé → Feature flags** : activer ou désactiver une fonctionnalité. Exemple : désactiver `tasks.auto_accept` pour valider les tâches IA à la main.
- **Paramètres → Données** : sauvegarder, restaurer, déplacer le dossier audio, exporter les paramètres.
- Lancement en mode dépannage : `mivory.exe --safe-mode` (widget, raccourcis et IA désactivés).

### 14.13 Exporter la bibliothèque audio

1. Ouvrir **Bibliothèque audio**.
2. Filtrer (langue, projet, « transcription vérifiée » uniquement).
3. Cliquer sur **Exporter le dataset**, choisir le dossier.
4. Résultat : fichiers `.flac` + `metadata.csv`, chargeable avec `datasets.load_dataset("audiofolder", data_dir=...)`.

### 14.14 Raccourcis par défaut

| Action | Raccourci | Portée |
|---|---|---|
| Démarrer / arrêter une note vocale | `Ctrl+Alt+N` | Global |
| Note texte rapide | `Ctrl+Alt+T` | Global |
| Afficher / masquer le widget | `Ctrl+Alt+W` | Global |
| Ouvrir l'application | `Ctrl+Alt+P` | Global |
| Annuler l'enregistrement | `Échap` | Pendant l'enregistrement |
| Projet favori 1 à 9 | `1`–`9` | Pendant l'enregistrement |
| Nouvelle tâche | `Ctrl+Shift+N` | Application |
| Recherche | `Ctrl+K` | Application |

Tous les raccourcis se changent dans **Paramètres → Capture et raccourcis**.

### 14.15 Quitter et mettre à jour

- Fermer la fenêtre la réduit dans la zone de notification. Pour quitter : clic droit sur l'icône → **Quitter**. Les traitements IA en cours reprennent au prochain lancement.
- Mise à jour : l'application signale une nouvelle version. Cliquer sur **Installer et redémarrer**.

---

## 15. Plan de livraison (périmètre 1.0 complet)

| Jalon | Contenu | Durée indicative |
|---|---|---|
| **M0 — Socle** | Projet Tauri, CI GitHub Actions, DB + migrations, tray, single instance, autostart, service Paramètres + feature flags, secrets, logs. | 1–2 semaines |
| **M1 — Capture** | Widget, raccourci bascule, indicateurs REC (widget, tray, son, bandeau), enregistrement FLAC, note texte, projets + projet par défaut, liste des notes. | 2 semaines |
| **M2 — IA** | Couche fournisseurs générique, adaptateurs HF ASR + OpenAI-compatible, profils + test, file de jobs, pipeline STT → LLM, création automatique des tâches, fiche note. **Banc d'essai et choix du modèle LLM** (section 9.7). | 3–4 semaines |
| **M3 — Organisation** | Tâches, kanban personnalisable, planning notes + tâches, tableaux de bord, Ma journée, recherche FTS. | 3 semaines |
| **M4 — E-mail** | SMTP Gmail, récapitulatif quotidien, rattrapage, aperçu, journal. | 1 semaine |
| **M5 — Audio et données** | Bibliothèque audio, export dataset, intégrité, sauvegarde/restauration, historique des versions. | 1–2 semaines |
| **M6 — Finition 1.0** | Adaptateur Anthropic, profil de secours, i18n FR/EN, thème, installeur NSIS, updater, tests E2E, documentation. | 2 semaines |
| **Après 1.0** | P2 : synchro Google Calendar / Outlook, STT local, interface en malgache, tâches récurrentes, plan de la journée IA, signature Authenticode, version portable. | — |

---

## 16. Indicateurs de succès

- Temps entre raccourci et début d'enregistrement < 300 ms.
- 0 enregistrement involontaire ou non signalé.
- ≥ 90 % des notes analysées sans erreur.
- ≥ 80 % des tâches créées par l'IA conservées (non supprimées) après 7 jours.
- Récapitulatif quotidien envoyé ≥ 95 % des jours où le PC est allumé.
- 0 note perdue, 0 fichier audio perdu.

---

## 17. Points encore ouverts

1. **Modèle LLM** : choisi par le banc d'essai de M2 (section 9.7).
2. **Licence** : MIT. Fichier `LICENSE` à la racine du dépôt, champ `license = "MIT"` dans `Cargo.toml` et `package.json`. Vérifier que les dépendances ont des licences compatibles (`cargo deny` dans la CI).

### 17.1 Règles liées au dépôt public

- Aucun secret dans le dépôt : pas de jeton Hugging Face, pas de mot de passe SMTP, pas de clé de signature. Les secrets de CI sont dans les GitHub Secrets.
- `.gitignore` exclut les données locales, les fichiers audio, les bases SQLite et les fichiers `.env`.
- Les fixtures audio de test (`tests/fixtures/audio/`) ne contiennent que des enregistrements créés pour les tests, jamais de vraies notes personnelles.
- Analyse de secrets automatique dans la CI (ex. `gitleaks`) avant chaque fusion.

---

## 18. Décisions validées

| # | Sujet | Décision |
|---|---|---|
| D1 | Stack | Tauri 2 : Rust + React/TypeScript. |
| D2 | IA | Cloud, Hugging Face par défaut, avec une couche générique : fournisseur et modèle changeables par configuration. |
| D3 | Projets | Pas de note « dispersée ». Un projet par défaut existe toujours. Sans changement dans le widget, la note va dans ce projet. |
| D4 | Raccourci | `Ctrl+Alt+N`, modifiable via le système de paramètres. Système de feature flags ajouté. |
| D5 | Enregistrement | Même touche pour démarrer et arrêter. État d'enregistrement affiché très clairement. |
| D6 | Types de notes | Vocales et texte. |
| D7 | Tâches IA | Créées automatiquement. |
| D8 | Langues des notes | Français, malgache, anglais. |
| D9 | Audio | Conservé en permanence, base audio de qualité (FLAC, métadonnées, export dataset). |
| D10 | E-mail | Un seul récapitulatif quotidien, heure configurable (défaut 07:00), Gmail. |
| D11 | Usage | Personnel, mais installeur `.exe` installable sur d'autres postes Windows. |
| D12 | Kanban | Statuts par défaut validés, colonnes modifiables par projet. |
| D13 | Planning | Notes + échéances + tâches planifiées. Synchro d'agenda après la 1.0. |
| D14 | Périmètre | Toute la 1.0 (P0 + P1). |
| D15 | Modèle LLM | Pas encore choisi. Banc d'essai pendant M2. |
| D16 | Langue de l'analyse | Français par défaut, choisie dans l'assistant de premier lancement, modifiable ensuite. |
| D17 | Projet du widget | Le projet sélectionné reste actif d'une note à l'autre. |
| D18 | Nom | **Mivory**. |
| D19 | Dépôt et mises à jour | GitHub public, mises à jour via GitHub Releases. |
| D20 | Projet par défaut | Nommé **Mivory** (renommable, non supprimable). |
| D21 | Licence | MIT. |
