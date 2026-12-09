pub mod commands;
pub mod portable;
pub mod single_instance;

use commands::AppState;
use portable::PortablePaths;
use tauri::window::Color;
use tauri::{WebviewUrl, WebviewWindowBuilder};

pub const MAIN_WINDOW_LABEL: &str = "main";
pub const MAIN_WINDOW_TITLE: &str = "AI Chara-Play — Salotto Letterario";

/// Avvia l'applicazione desktop nativa AI Chara-Play con profilo WebView2 portatile.
pub fn run() {
    let portable_paths = PortablePaths::detect()
        .expect("Impossibile determinare la cartella portatile di AI Chara-Play");
    portable_paths
        .ensure_directories()
        .expect("Impossibile creare le cartelle portatili (data, models, runtime)");

    let webview_data_dir = portable_paths.webview_data_dir.clone();

    tauri::Builder::default()
        .manage(AppState::new(portable_paths))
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
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::window_minimize,
            commands::window_toggle_maximize,
            commands::window_is_maximized,
            commands::window_close,
            commands::open_portable_folder,
        ])
        .run(tauri::generate_context!())
        .expect("Errore durante l'esecuzione di AI Chara-Play");
}
