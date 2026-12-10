// Domaines : un dossier par domaine, memes noms que `src/features/` cote frontend.
// `<domaine>/mod.rs` = logique et SQL ; `<domaine>/commands.rs` = commandes Tauri (IPC).
pub mod audio_library;
pub mod backup;
pub mod digest;
pub mod kanban;
pub mod notes;
pub mod projects;
pub mod tasks;

// Infrastructure partagee.
pub mod ai;
pub mod app_state;
pub mod audio;
pub mod cli;
pub mod db;
pub mod error;
pub mod events;
pub mod i18n;
pub mod jobs;
pub mod mail;
pub mod mcp;
pub mod notify;
pub mod scheduler;
pub mod secrets;
pub mod settings;
pub mod system;

use app_state::{AppPaths, AppState};
use cli::Cli;
use error::AppError;
use settings::SettingsStore;
use std::path::Path;
use std::sync::Arc;
use tauri::{Manager, WindowEvent};
use tracing_appender::rolling::{Builder as RollingBuilder, Rotation};

/// Garde le thread d'ecriture des logs en vie.
struct LogGuard(#[allow(dead_code)] tracing_appender::non_blocking::WorkerGuard);

/// Logs : rotation quotidienne, 14 fichiers (PRD 7). Jamais de contenu de note (L-07).
fn init_logging(dir: &Path, level: Option<&str>) -> Option<LogGuard> {
    let appender = RollingBuilder::new()
        .rotation(Rotation::DAILY)
        .filename_prefix("ai-note")
        .filename_suffix("log")
        .max_log_files(14)
        .build(dir)
        .ok()?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    let default = if cfg!(debug_assertions) { "debug" } else { "info" };
    let filter = tracing_subscriber::EnvFilter::try_new(level.unwrap_or(default))
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(default));
    tracing_subscriber::fmt().with_writer(writer).with_ansi(false).with_env_filter(filter).try_init().ok()?;
    Some(LogGuard(guard))
}

pub fn run() {
    let cli = Cli::parse();

    tauri::Builder::default()
        // Doit etre le premier plugin (F-CORE-04) : un second lancement ouvre la fenetre existante.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            system::windows::open_main(app, None);
        }))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--minimized"])))
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            let handle = app.handle().clone();
            let paths = AppPaths::resolve(&cli);
            paths.create_all()?;
            if let Some(guard) = init_logging(&paths.logs, cli.log_level.as_deref()) {
                app.manage(guard);
            }
            tracing::info!("ai-note {} starting (safe_mode={})", env!("CARGO_PKG_VERSION"), cli.safe_mode);

            // Restauration demandee depuis les parametres : installee avant d'ouvrir la base (F-SET-09).
            backup::apply_pending_restore(&paths);
            let (db, settings) = tauri::async_runtime::block_on(async {
                let db = db::pool::connect(&paths.db_file).await?;
                let settings = SettingsStore::load(db.clone()).await?;
                Ok::<_, AppError>((db, settings))
            })?;
            app.manage(AppState { picked: Default::default(), recorder: Default::default(), db, settings, paths, cli: cli.clone(), job_notify: Arc::new(tokio::sync::Notify::new()) });

            // Recapitulatif, sauvegarde quotidienne, espace disque, integrite audio (stream "donnees").
            scheduler::spawn(handle.clone());

            // File de jobs IA (transcription, analyse) ; pas en mode sans echec (--safe-mode).
            if !cli.safe_mode {
                jobs::worker::spawn(handle.clone());
            }

            // Serveur MCP local pour Claude / ChatGPT ; pas en mode sans echec.
            if !cli.safe_mode {
                mcp::spawn(handle.clone());
            }

            // S1 : seul le dossier audio effectif est servi par le protocole asset (--data-dir, dossier deplace).
            system::windows::allow_audio_dir(&handle, &handle.state::<AppState>().audio_dir());

            system::tray::setup(&handle)?;
            system::autostart::spawn_sync(handle.clone());

            // Capture : fenetres widget/banniere, raccourcis globaux (inactifs en --safe-mode), recuperation apres crash.
            system::windows::init_capture_windows(&handle);
            system::hotkeys::spawn_sync(handle.clone());
            audio::recorder::spawn_recovery(handle.clone());

            if !cli.minimized {
                system::windows::open_main(&handle, None);
            }
            let state = handle.state::<AppState>();
            if cli.widget_allowed() && state.settings.get::<bool>("widget.visible") {
                if let Some(w) = handle.get_webview_window("widget") {
                    let _ = w.show();
                }
            }
            Ok(())
        })
        // F-CORE-02 : fermer une fenetre la masque, l'application reste dans la zone de notification.
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            // capture
            audio::commands::capture_toggle,
            audio::commands::capture_start,
            audio::commands::capture_stop,
            audio::commands::capture_cancel,
            audio::commands::capture_state,
            audio::commands::capture_set_project,
            audio::commands::audio_list_devices,
            audio::commands::audio_level_test_start,
            audio::commands::audio_level_test_stop,
            audio::commands::hotkeys_validate,
            audio::commands::widget_set_expanded,
            audio::commands::widget_reset_position,
            audio::commands::widget_save_position,
            audio::commands::widget_hide,
            audio::commands::window_open_main,
            audio::commands::window_open_quick_note,
            audio::commands::capture_notify_saved,
            // projets
            projects::commands::projects_list,
            projects::commands::projects_get,
            projects::commands::projects_get_default,
            projects::commands::projects_create,
            projects::commands::projects_update,
            projects::commands::projects_archive,
            projects::commands::projects_delete,
            // notes
            notes::commands::notes_list,
            notes::commands::notes_get,
            notes::commands::notes_create_text,
            notes::commands::notes_update_content,
            notes::commands::notes_list_versions,
            notes::commands::notes_restore_version,
            notes::commands::notes_move,
            notes::commands::notes_archive,
            notes::commands::notes_trash,
            notes::commands::notes_restore,
            notes::commands::notes_empty_trash,
            notes::commands::notes_set_verified,
            notes::commands::notes_set_language,
            notes::commands::notes_search,
            notes::commands::notes_export_markdown,
            // taches
            tasks::commands::tasks_list,
            tasks::commands::tasks_get,
            tasks::commands::tasks_create,
            tasks::commands::tasks_update,
            tasks::commands::tasks_move,
            tasks::commands::tasks_delete,
            tasks::commands::tasks_restore,
            tasks::commands::subtasks_create,
            tasks::commands::subtasks_update,
            tasks::commands::subtasks_delete,
            tasks::commands::tasks_link_note,
            tasks::commands::tasks_unlink_note,
            tasks::commands::tasks_my_day,
            tasks::commands::tasks_recent_ai,
            tasks::commands::dashboard_get,
            tasks::commands::stats_get,
            // kanban
            kanban::commands::kanban_list_columns,
            kanban::commands::kanban_create_column,
            kanban::commands::kanban_rename_column,
            kanban::commands::kanban_reorder_columns,
            kanban::commands::kanban_set_column_hidden,
            kanban::commands::kanban_delete_column,
            // parametres
            settings::commands::settings_schema,
            settings::commands::settings_get_all,
            settings::commands::settings_set,
            settings::commands::settings_reset,
            settings::commands::flags_get_all,
            settings::commands::flags_set,
            settings::commands::flags_reset,
            settings::commands::settings_export,
            settings::commands::settings_import,
            settings::commands::secrets_set,
            settings::commands::secrets_delete,
            settings::commands::secrets_has,
            settings::commands::mcp_token_get,
            settings::commands::mcp_token_regenerate,
            settings::commands::app_runtime_info,
            settings::commands::backup_now,
            // recapitulatif, bibliotheque audio, donnees
            digest::commands::mail_send_test,
            digest::commands::digest_preview,
            digest::commands::digest_send_now,
            digest::commands::digest_log_list,
            audio_library::commands::audio_library_list,
            audio_library::commands::audio_library_stats,
            audio_library::commands::audio_integrity_check,
            audio_library::commands::audio_export_dataset,
            audio_library::commands::audio_move_dir,
            backup::commands::backup_create,
            backup::commands::backup_restore,
            backup::commands::app_open_folder,
            system::dialog::dialog_pick,
            // pipeline IA
            ai::commands::ai_profiles_list,
            ai::commands::ai_profiles_create,
            ai::commands::ai_profiles_update,
            ai::commands::ai_profiles_delete,
            ai::commands::ai_profile_test,
            ai::commands::ai_reanalyze,
            ai::commands::ai_retry,
            ai::commands::ai_manual_prompt,
            ai::commands::ai_manual_apply,
            ai::commands::ai_prompt_get,
            ai::commands::ai_prompt_set,
            ai::commands::ai_prompt_reset,
            ai::commands::dictionary_list,
            ai::commands::dictionary_set,
            ai::commands::jobs_status,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ai-note");
}
