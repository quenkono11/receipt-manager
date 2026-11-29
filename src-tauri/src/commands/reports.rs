use crate::domain::report;
use crate::error::AppResult;
use crate::state::AppState;
use crate::storage::folder as storage;
use serde_json::Value;
use tauri::State;

// Authoritative report aggregation: receipts are read from the configured folder in Rust
// (not recomputed in the frontend) to guarantee parity with the Electron fixtures.
#[tauri::command]
pub async fn build_report(
    state: State<'_, AppState>,
    period: String,
    anchor: String,
    currency: String,
) -> AppResult<Value> {
    let folder = { state.inner.lock().await.config.folder.clone() };
    let receipts = match folder {
        Some(dir) => {
            let refreshed = storage::refresh(&dir).await?;
            refreshed.receipts
        }
        None => vec![],
    };
    Ok(report::build_report(&receipts, &period, &anchor, &currency))
}