pub mod commands;
pub mod config;
pub mod domain;
pub mod error;
pub mod migration;
pub mod state;
pub mod storage;
pub mod updates;
pub mod watcher;

use state::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let state = AppState::new(app.handle())?;

            // Background: startup update check (mirrors Electron did-finish-load -> checkUpdates()).
            {
                let app_handle = app.handle().clone();
                let inner = state.inner.clone();
                let http = state.http.clone();
                tauri::async_runtime::spawn(async move {
                    let should = {
                        let g = inner.lock().await;
                        g.config.check_updates.unwrap_or(true) && g.update_repo.is_some()
                    };
                    if should {
                        crate::commands::app::run_check(&app_handle, &inner, &http).await;
                    }
                });
            }

            // Start the folder watcher when a folder is already configured (mirrors Electron startWatcher()).
            {
                let folder = tauri::async_runtime::block_on(async {
                    state.inner.lock().await.config.folder.clone()
                });
                if let Some(folder) = folder {
                    let _ = crate::watcher::start_watcher(app.handle(), &state, folder);
                }
            }

            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::get_state,
            commands::app::set_language,
            commands::app::set_theme,
            commands::app::set_check_updates,
            commands::app::open_release,
            commands::folder::choose_folder,
            commands::folder::open_folder,
            commands::receipts::list_receipts,
            commands::receipts::save_receipt,
            commands::receipts::delete_receipt,
            commands::receipts::import_receipts,
            commands::receipts::preview_totals,
            commands::catalogs::list_stores,
            commands::catalogs::upsert_store,
            commands::catalogs::delete_store,
            commands::catalogs::list_categories,
            commands::catalogs::upsert_category,
            commands::catalogs::delete_category,
            commands::reports::build_report,
            commands::export::export_csv,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
