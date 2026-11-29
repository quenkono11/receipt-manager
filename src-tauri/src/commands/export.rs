use crate::domain::money;
use crate::domain::report;
use crate::error::AppResult;
use crate::state::AppState;
use crate::storage::folder as storage;
use tauri::State;
use tauri_plugin_dialog::DialogExt;

// Builds the CSV in Rust (authoritative totals) and writes it to a native save-dialog target.
// The frontend supplies the translated headers and the language for number/decimal formatting.
#[tauri::command]
pub async fn export_csv(
    state: State<'_, AppState>,
    app: tauri::AppHandle,
    period: String,
    anchor: String,
    currency: String,
    lang: String,
    headers: Vec<String>,
    name: String,
) -> AppResult<serde_json::Value> {
    let folder = { state.inner.lock().await.config.folder.clone() }
        .ok_or_else(|| crate::error::msg("no folder"))?;
    let refreshed = storage::refresh(&folder).await?;
    let receipts = refreshed.receipts;

    // Select exactly the receipts in the current period/currency, mirroring the JS overview.
    let report = report::build_report(&receipts, &period, &anchor, &currency);
    let selected = report.get("receipts").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let digit_count = money::currency_digits(&currency);
    let text = report::receipts_to_csv(&selected, &currency, digit_count, &lang, &headers);

    let path = app.dialog().file().set_file_name(&name).add_filter("CSV", &["csv"]).blocking_save_file();
    let Some(path) = path else {
        return Ok(serde_json::json!({ "canceled": true }));
    };
    let path = path.into_path().map_err(|e| crate::error::msg(e.to_string()))?;
    tokio::fs::write(path, text).await?;
    Ok(serde_json::json!({ "ok": true }))
}