use crate::config::save_config;
use crate::error::{msg, AppResult};
use crate::state::AppState;
use crate::storage::folder as storage;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::State;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogResult};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChooseResult {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canceled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<crate::commands::app::AppStateDto>,
}

async fn folder_writable(p: &Path) -> bool {
    tokio::fs::metadata(p).await.map(|m| m.is_dir()).unwrap_or(false)
}

fn lang_of(state: &AppState) -> String {
    state
        .inner
        .try_lock()
        .map(|g| g.config.language.clone().unwrap_or_else(|| "en".into()))
        .unwrap_or_else(|_| "en".into())
}

// Mirrors main.js folder:choose: move/copy/leave prompt when the previous folder still holds receipts.
async fn migrate_old_folder(old: &Path, target: &Path, move_mode: bool) -> AppResult<()> {
    let mut rd = tokio::fs::read_dir(old).await?;
    let mut files: Vec<String> = Vec::new();
    while let Ok(Some(entry)) = rd.next_entry().await {
        if let Ok(name) = entry.file_name().into_string() {
            if storage::is_receipt_file_name(&name) {
                files.push(name);
            }
        }
    }
    for name in files {
        let src = old.join(&name);
        let dst = target.join(&name);
        match tokio::fs::copy(&src, &dst).await {
            Ok(_) => {
                if move_mode {
                    let _ = tokio::fs::remove_file(&src).await;
                }
            }
            Err(_) => { /* already exists in target: keep the target's version */ }
        }
    }
    Ok(())
}

async fn folder_has_receipts(dir: &Path) -> AppResult<bool> {
    let mut rd = tokio::fs::read_dir(dir).await?;
    while let Ok(Some(entry)) = rd.next_entry().await {
        if let Ok(name) = entry.file_name().into_string() {
            if storage::is_receipt_file_name(&name) && name != storage::STORES_FILE && name != storage::CATEGORIES_FILE {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

#[tauri::command]
pub async fn choose_folder(state: State<'_, AppState>, app: tauri::AppHandle) -> AppResult<ChooseResult> {
    let current = { state.inner.lock().await.config.folder.clone() };
    let folder = app.dialog().file().blocking_pick_folder();
    let Some(target_path) = folder else {
        return Ok(ChooseResult { canceled: Some(true), error: None, state: None });
    };
    let target: PathBuf = target_path.into_path().map_err(|e| msg(e.to_string()))?;
    if !folder_writable(&target).await {
        return Ok(ChooseResult { canceled: None, error: Some("not-writable".into()), state: None });
    }

    // Old -> new: move / copy / leave (parity with the Electron 3-button dialog).
    if let Some(old) = &current {
        if old != &target && folder_writable(old).await && folder_has_receipts(old).await.unwrap_or(false) {
            let lang = lang_of(&state);
            let (title, text, move_l, copy_l, leave_l) = if lang == "de" {
                (
                    "Vorhandene Belege gefunden",
                    "Der bisherige Ordner enthält Belege. Was soll damit passieren?",
                    "In neuen Ordner verschieben",
                    "In neuen Ordner kopieren",
                    "Dort belassen",
                )
            } else {
                (
                    "Existing receipts found",
                    "The previous folder contains receipts. What should happen to them?",
                    "Move to new folder",
                    "Copy to new folder",
                    "Leave them where they are",
                )
            };
            let resp = app
                .dialog()
                .message(text)
                .title(title)
                .buttons(MessageDialogButtons::YesNoCancelCustom(
                    move_l.to_string(),
                    copy_l.to_string(),
                    leave_l.to_string(),
                ))
                .blocking_show_with_result();
            let choice = match resp {
                MessageDialogResult::Custom(s) if s == move_l => 0,
                MessageDialogResult::Custom(s) if s == copy_l => 1,
                _ => 2,
            };
            match choice {
                0 => migrate_old_folder(old, &target, true).await?,
                1 => migrate_old_folder(old, &target, false).await?,
                _ => {}
            }
        }
    }

    {
        let mut inner = state.inner.lock().await;
        inner.config.folder = Some(target.clone());
        save_config(&inner.config_path, &inner.config)?;
        crate::watcher::stop_watcher(&mut inner);
        inner.folder_generation += 1;
    }
    let _ = crate::watcher::start_watcher(&app, &state, target);
    let st = crate::commands::app::get_state(state, app).await?;
    Ok(ChooseResult { canceled: None, error: None, state: Some(st) })
}

#[tauri::command]
pub async fn open_folder(state: State<'_, AppState>) -> AppResult<()> {
    let folder = { state.inner.lock().await.config.folder.clone() };
    if let Some(f) = folder {
        let _ = tauri_plugin_opener::open_path(f.to_string_lossy().to_string(), None::<&str>);
    }
    Ok(())
}