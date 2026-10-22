pub mod ai;
pub mod audio;
pub mod app_state;
pub mod cli;
pub mod commands;
pub mod db;
pub mod error;
pub mod jobs;
pub mod mail;
pub mod mcp;
pub mod notify;
pub mod scheduler;
pub mod secrets;
pub mod services;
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
            services::backup::apply_pending_restore(&paths);
            let (db, settings) = tauri::async_runtime::block_on(async {
                let db = db::pool::connect(&paths.db_file).await?;
                let settings = SettingsStore::load(db.clone()).await?;
                Ok::<_, AppError>((db, settings))
            })?;
            app.manage(AppState { recorder: Default::default(), db, settings, paths, cli: cli.clone(), job_notify: Arc::new(tokio::sync::Notify::new()) });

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
            commands::capture::capture_toggle,
            commands::capture::capture_start,
            commands::capture::capture_stop,
            commands::capture::capture_cancel,
            commands::capture::capture_state,
            commands::capture::capture_set_project,
            commands::capture::audio_list_devices,
            commands::capture::audio_level_test_start,
            commands::capture::audio_level_test_stop,
            commands::capture::hotkeys_validate,
            commands::capture::widget_set_expanded,
            commands::capture::widget_reset_position,
            commands::capture::widget_save_position,
            commands::capture::widget_hide,
            commands::capture::window_open_main,
            commands::capture::window_open_quick_note,
            commands::capture::capture_notify_saved,
            // projets
            commands::projects::projects_list,
            commands::projects::projects_get,
            commands::projects::projects_get_default,
            commands::projects::projects_create,
            commands::projects::projects_update,
            commands::projects::projects_archive,
            commands::projects::projects_delete,
            // notes
            commands::notes::notes_list,
            commands::notes::notes_get,
            commands::notes::notes_create_text,
            commands::notes::notes_update_content,
            commands::notes::notes_list_versions,
            commands::notes::notes_restore_version,
            commands::notes::notes_move,
            commands::notes::notes_archive,
            commands::notes::notes_trash,
            commands::notes::notes_restore,
            commands::notes::notes_empty_trash,
            commands::notes::notes_set_verified,
            commands::notes::notes_set_language,
            commands::notes::notes_search,
            commands::notes::notes_export_markdown,
            // taches
            commands::tasks::tasks_list,
            commands::tasks::tasks_get,
            commands::tasks::tasks_create,
            commands::tasks::tasks_update,
            commands::tasks::tasks_move,
            commands::tasks::tasks_delete,
            commands::tasks::tasks_restore,
            commands::tasks::subtasks_create,
            commands::tasks::subtasks_update,
            commands::tasks::subtasks_delete,
            commands::tasks::tasks_link_note,
            commands::tasks::tasks_unlink_note,
            commands::tasks::tasks_my_day,
            commands::tasks::tasks_recent_ai,
            commands::tasks::dashboard_get,
            commands::tasks::stats_get,
            // kanban
            commands::kanban::kanban_list_columns,
            commands::kanban::kanban_create_column,
            commands::kanban::kanban_rename_column,
            commands::kanban::kanban_reorder_columns,
            commands::kanban::kanban_set_column_hidden,
            commands::kanban::kanban_delete_column,
            // parametres
            commands::settings::settings_schema,
            commands::settings::settings_get_all,
            commands::settings::settings_set,
            commands::settings::settings_reset,
            commands::settings::flags_get_all,
            commands::settings::flags_set,
            commands::settings::flags_reset,
            commands::settings::settings_export,
            commands::settings::settings_import,
            commands::settings::secrets_set,
            commands::settings::secrets_delete,
            commands::settings::secrets_has,
            commands::settings::mcp_token_get,
            commands::settings::mcp_token_regenerate,
            commands::settings::app_runtime_info,
            commands::settings::backup_now,
            // recapitulatif, bibliotheque audio, donnees
            commands::digest::mail_send_test,
            commands::digest::digest_preview,
            commands::digest::digest_send_now,
            commands::digest::digest_log_list,
            commands::audio_library::audio_library_list,
            commands::audio_library::audio_library_stats,
            commands::audio_library::audio_integrity_check,
            commands::audio_library::audio_export_dataset,
            commands::audio_library::audio_move_dir,
            commands::data::backup_create,
            commands::data::backup_restore,
            commands::data::app_open_folder,
            // pipeline IA
            commands::ai::ai_profiles_list,
            commands::ai::ai_profiles_create,
            commands::ai::ai_profiles_update,
            commands::ai::ai_profiles_delete,
            commands::ai::ai_profile_test,
            commands::ai::ai_reanalyze,
            commands::ai::ai_retry,
            commands::ai::ai_prompt_get,
            commands::ai::ai_prompt_set,
            commands::ai::ai_prompt_reset,
            commands::ai::dictionary_list,
            commands::ai::dictionary_set,
            commands::ai::jobs_status,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ai-note");
}
