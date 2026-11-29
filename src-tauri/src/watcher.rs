use crate::state::AppState;
use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

// Paths the app itself just wrote. The watcher ignores these for a short window so a
// save -> reload cycle does not echo back as an external `data:changed` event.
static SELF_WRITES: LazyLock<Mutex<HashMap<PathBuf, Instant>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
const SELF_WRITE_TTL: Duration = Duration::from_secs(2);

/// Record that `path` was written by the app (call right before/after an atomic rename).
pub fn mark_self_write(path: &Path) {
    if let Ok(mut m) = SELF_WRITES.lock() {
        m.insert(path.to_path_buf(), Instant::now());
    }
}

fn was_self_write(path: &Path) -> bool {
    let Ok(mut m) = SELF_WRITES.lock() else { return false; };
    let now = Instant::now();
    m.retain(|_, t| now.duration_since(*t) < SELF_WRITE_TTL);
    matches!(m.get(path), Some(t) if now.duration_since(*t) < SELF_WRITE_TTL)
}

pub fn stop_watcher(inner: &mut crate::state::InnerState) {
    inner.watcher = None; // dropping stops
}

pub fn start_watcher(app: &AppHandle, state: &AppState, folder: PathBuf) -> crate::error::AppResult<()> {
    let app_handle = app.clone();
    let debounce_ms = 250u64;

    let mut watcher = RecommendedWatcher::new(
        move |res: Result<Event, notify::Error>| {
            let Ok(event) = res else { return; };
            let mut relevant = false;
            for p in &event.paths {
                if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                    if name.to_lowercase().ends_with(".json") && !was_self_write(p) {
                        relevant = true;
                        break;
                    }
                }
            }
            if !relevant { return; }
            let app2 = app_handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(debounce_ms)).await;
                let _ = app2.emit("data:changed", ());
            });
        },
        Config::default(),
    ).map_err(|e| crate::error::msg(e.to_string()))?;

    watcher.watch(&folder, RecursiveMode::NonRecursive).map_err(|e| crate::error::msg(e.to_string()))?;
    let mut inner = tauri::async_runtime::block_on(state.inner.lock());
    inner.watcher = Some(watcher);
    Ok(())
}