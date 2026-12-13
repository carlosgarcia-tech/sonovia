//! Sonovia desktop shell.
//!
//! The webview only talks to the commands in [`commands`]; all business rules
//! live in the shared `sonovia-*` crates.

mod commands;
mod error;
mod state;

use tauri::Manager;

use state::AppState;

/// Starts the Tauri application.
///
/// # Errors
///
/// Returns any error raised while resolving the data directory, opening the
/// store or initializing the window.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let state = AppState::new(&data_dir)?;
            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_library,
            commands::inspect_book,
            commands::render_chapter,
            commands::assemble_book,
            commands::load_book,
            commands::save_resume,
            commands::clear_resume,
            commands::engine_setting,
            commands::set_engine_setting,
            commands::model_status,
            commands::download_models,
            commands::cancel_model_download,
        ])
        .run(tauri::generate_context!())
}
