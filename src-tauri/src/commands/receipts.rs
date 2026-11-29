use crate::error::{msg, AppResult};
use crate::state::AppState;
use crate::storage::folder as storage;
use tauri::State;
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub async fn list_receipts(state: State<'_, AppState>) -> AppResult<storage::RefreshResult> {
    let folder = { state.inner.lock().await.config.folder.clone() };
    let Some(dir) = folder else { return Ok(storage::RefreshResult::default()); };
    let _guard = state.mutation_lock.lock().await;
    storage::refresh(&dir).await
}

#[tauri::command]
pub async fn save_receipt(state: State<'_, AppState>, input: serde_json::Value, existing_key: Option<String>) -> AppResult<serde_json::Value> {
    let folder = { state.inner.lock().await.config.folder.clone() }.ok_or_else(|| msg("no folder"))?;
    let _guard = state.mutation_lock.lock().await;
    let receipt = storage::save_receipt(&folder, input, existing_key).await?;
    Ok(serde_json::json!({ "receipt": receipt }))
}

#[tauri::command]
pub async fn delete_receipt(state: State<'_, AppState>, key: String) -> AppResult<serde_json::Value> {
    let folder = { state.inner.lock().await.config.folder.clone() }.ok_or_else(|| msg("no folder"))?;
    let _guard = state.mutation_lock.lock().await;
    storage::delete_receipt(&folder, &key).await?;
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
pub async fn import_receipts(state: State<'_, AppState>, app: tauri::AppHandle) -> AppResult<serde_json::Value> {
    let folder = { state.inner.lock().await.config.folder.clone() }.ok_or_else(|| msg("no folder"))?;
    let files = app.dialog().file().add_filter("JSON", &["json"]).blocking_pick_files();
    let Some(files) = files else { return Ok(serde_json::json!({ "canceled": true })); };
    let paths: Vec<String> = files.into_iter().filter_map(|f| f.into_path().ok().map(|p| p.to_string_lossy().to_string())).collect();
    let _guard = state.mutation_lock.lock().await;
    let res = storage::import_files(&folder, paths).await?;
    Ok(serde_json::to_value(res)?)
}

#[tauri::command]
pub async fn preview_totals(draft: serde_json::Value) -> AppResult<crate::domain::receipt::Totals> {
    Ok(crate::domain::receipt::receipt_totals_json(&draft))
}
