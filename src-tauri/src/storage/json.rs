use crate::error::AppResult;
use serde::Serialize;
use std::path::Path;
use tokio::fs;

pub async fn write_json_atomic<T: Serialize>(file: &Path, data: &T) -> AppResult<()> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).await?;
    }
    let pid = std::process::id();
    let ts = chrono::Utc::now().timestamp_millis();
    let tmp = file.with_extension(format!("json.{}.{}.tmp", pid, ts));
    let json = serde_json::to_string_pretty(data)?;
    fs::write(&tmp, format!("{}\n", json)).await?;
    crate::watcher::mark_self_write(file);
    fs::rename(&tmp, file).await?;
    Ok(())
}

pub async fn read_json_value(file: &Path) -> AppResult<serde_json::Value> {
    let s = fs::read_to_string(file).await?;
    Ok(serde_json::from_str(&s)?)
}
