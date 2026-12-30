pub mod backups;
pub mod chat_service;
pub mod commands;
pub mod db;
pub mod downloads;
pub mod engine_log;
pub mod events_hub;
pub mod exporters;
pub mod importers;
pub mod lan_auth;
pub mod lan_server;
pub mod lan_tls;
pub mod llama_orchestrator;
pub mod migration;
pub mod model_manager;
pub mod portable;
pub mod prompt_builder;
pub mod runtime_manager;
pub mod simulator;
pub mod single_instance;
pub mod story_history;
pub mod updater;

use commands::AppState;
use db::DatabaseManager;
use portable::PortablePaths;
use tauri::window::Color;
use tauri::{Manager, RunEvent, WebviewUrl, WebviewWindowBuilder};

pub const MAIN_WINDOW_LABEL: &str = "main";
pub const MAIN_WINDOW_TITLE: &str = "AI Chara-Play — Salotto Letterario";

#[cfg(windows)]
fn message_box(title: &str, message: &str, style: u32) -> i32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW;

    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (title, message) = (wide(title), wide(message));
    unsafe { MessageBoxW(std::ptr::null_mut(), message.as_ptr(), title.as_ptr(), style) }
}

#[cfg(windows)]
fn show_fatal_error_dialog(title: &str, message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK};
    message_box(title, message, MB_OK | MB_ICONERROR);
}

#[cfg(windows)]
fn ask_yes_no(title: &str, message: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONWARNING, MB_YESNO};
    message_box(title, message, MB_YESNO | MB_ICONWARNING) == IDYES
}

#[cfg(not(windows))]
fn show_fatal_error_dialog(title: &str, message: &str) {
    eprintln!("[{title}] {message}");
}

#[cfg(not(windows))]
fn ask_yes_no(_title: &str, _message: &str) -> bool {
    false
}

fn fatal_startup_exit(message: &str) -> ! {
    show_fatal_error_dialog("AI Chara-Play — Errore di avvio", message);
    std::process::exit(1);
}

/// L'archivio non si apre: se c'è una copia valida propone di ripartire da lì.
fn recover_or_exit(
    paths: &PortablePaths,
    err: &str,
) -> (DatabaseManager, db::MigrationReport) {
    if let Some(when) = backups::latest_valid_label(&paths.backups_dir) {
        let question = format!(
            "L'archivio delle storie non si apre.\n\nPosso ripartire dalla copia di sicurezza del {when}. \
             L'archivio attuale non viene cancellato: resta nella cartella «data».\n\nRipristino la copia?\n\nDettagli: {err}"
        );
        if ask_yes_no("AI Chara-Play — Archivio danneggiato", &question) {
            let retried = backups::recover_latest(&paths.backups_dir, &paths.db_path)
                .and_then(|_| DatabaseManager::open_and_migrate(paths));
            match retried {
                Ok(pair) => return pair,
                Err(e) => fatal_startup_exit(&format!("Il ripristino non è riuscito: {e}")),
            }
        }
    }
    fatal_startup_exit(&format!(
        "Impossibile inizializzare o migrare l'archivio locale SQLite.\nI file esistenti non sono stati modificati.\n\nDettagli: {err}"
    ))
}

/// Avvia l'applicazione desktop nativa AI Chara-Play con profilo WebView2 portatile e SQLite locale.
pub fn run() {
    let portable_paths = match PortablePaths::detect() {
        Ok(paths) => paths,
        Err(err) => fatal_startup_exit(&format!(
            "Impossibile individuare la cartella portatile di AI Chara-Play:\n{err}"
        )),
    };

    if let Err(err) = portable_paths.ensure_directories() {
        fatal_startup_exit(&format!(
            "Impossibile preparare le cartelle portatili (data, models, runtime):\n{err}"
        ));
    }

    let (db_manager, migration_report) = match DatabaseManager::open_and_migrate(&portable_paths) {
        Ok(pair) => pair,
        Err(err) => recover_or_exit(&portable_paths, &err),
    };
    // Toglie i resti di una chiusura improvvisa: le risposte lasciate a metà restano, segnate come tali.
    let _ = db_manager.cleanup_after_restart();

    let webview_data_dir = portable_paths.webview_data_dir.clone();

    match tauri::Builder::default()
        .manage(AppState::new(portable_paths, db_manager, migration_report))
        .setup(move |app| {
            let mut builder = WebviewWindowBuilder::new(
                app,
                MAIN_WINDOW_LABEL,
                WebviewUrl::App("index.html".into()),
            )
            .title(MAIN_WINDOW_TITLE)
            .inner_size(1380.0, 880.0)
            .min_inner_size(980.0, 640.0)
            .center()
            .resizable(true)
            .decorations(false)
            .shadow(true)
            .transparent(false)
            .background_color(Color(18, 17, 20, 255));

            #[cfg(windows)]
            {
                builder = builder.data_directory(webview_data_dir.clone());
            }

            builder.build()?;
            if let Some(state) = app.try_state::<AppState>() {
                state.events.attach_app_handle(app.handle().clone());
                let lan = std::sync::Arc::clone(&state.lan);
                tauri::async_runtime::spawn(async move {
                    lan.maybe_auto_start().await;
                });
                // Copia di sicurezza del giorno: all'avvio e, se il programma resta aperto, dopo mezzanotte.
                let (db, dir) = (
                    std::sync::Arc::clone(&state.db),
                    state.portable.backups_dir.clone(),
                );
                std::thread::spawn(move || loop {
                    if let Err(err) = backups::ensure_daily_backup(&db, &dir) {
                        eprintln!("Copia di sicurezza non riuscita: {err}");
                    }
                    std::thread::sleep(std::time::Duration::from_secs(1800));
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::window_minimize,
            commands::window_toggle_maximize,
            commands::window_is_maximized,
            commands::window_close,
            commands::open_portable_folder,
            commands::get_migration_status,
            commands::get_preferences,
            commands::update_preferences,
            commands::get_director_enabled,
            commands::set_director_enabled,
            commands::list_personas,
            commands::create_persona,
            commands::update_persona,
            commands::set_default_persona,
            commands::delete_persona,
            commands::list_characters,
            commands::create_character,
            commands::update_character,
            commands::delete_character,
            commands::list_scenarios,
            commands::create_scenario,
            commands::update_scenario,
            commands::delete_scenario,
            commands::list_stories,
            commands::get_story,
            commands::create_story,
            commands::update_story_settings,
            commands::delete_story,
            commands::send_simulated_message,
            commands::regenerate_simulated_variant,
            commands::edit_message,
            commands::set_message_variant,
            commands::rewind_story,
            commands::undo_rewind,
            commands::continue_story,
            commands::list_backups,
            commands::create_backup,
            commands::restore_backup,
            commands::update_memory,
            commands::list_lorebook,
            commands::create_lorebook_entry,
            commands::update_lorebook_entry,
            commands::delete_lorebook_entry,
            commands::export_story,
            commands::browse_chat_import_file,
            commands::list_export_files,
            commands::inspect_chat_import_file,
            commands::import_chat_from_file,
            commands::get_runtime_status,
            commands::install_runtime,
            commands::uninstall_runtime,
            commands::list_models_catalog,
            commands::open_model_page,
            commands::download_model,
            commands::cancel_model_download,
            commands::browse_gguf_file,
            commands::import_local_model,
            commands::activate_model,
            commands::delete_model,
            commands::extract_appearance_from_images,
            commands::cancel_vision_extraction,
            commands::start_ai_role,
            commands::stop_ai_role,
            commands::start_story_with_ai,
            commands::trigger_lore_event,
            commands::extract_lorebook_event_from_message,
            commands::regenerate_director_memory,
            commands::send_chat_message,
            commands::regenerate_chat_variant,
            commands::stop_generation,
            commands::get_updates_status,
            commands::set_update_include_prereleases,
            commands::check_github_updates,
            commands::browse_update_zip,
            commands::inspect_local_update_zip,
            commands::apply_local_update_zip,
            commands::download_github_update,
            commands::cancel_github_update,
            commands::apply_github_update,
            commands::get_lan_status,
            commands::set_lan_enabled,
            commands::set_lan_auto_start,
            commands::set_lan_port_config,
            commands::set_lan_interface,
            commands::regenerate_lan_pin,
            commands::disconnect_lan_device,
            commands::disconnect_all_lan_devices,
        ])
        .build(tauri::generate_context!())
    {
        Ok(app) => {
            app.run(|app_handle, event| {
                if matches!(event, RunEvent::Exit) {
                    if let Some(state) = app_handle.try_state::<AppState>() {
                        state.lan.stop_sync();
                        state.orchestrator.shutdown_sync();
                        state.db.checkpoint_wal();
                    }
                }
            });
        }
        Err(err) => {
            fatal_startup_exit(&format!(
                "Errore durante l'avvio della finestra nativa di AI Chara-Play:\n{err}"
            ));
        }
    }
}
