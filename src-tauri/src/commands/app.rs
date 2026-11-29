use crate::config::save_config;
use crate::error::AppResult;
use crate::state::AppState;
use serde::Serialize;
use std::sync::Arc;
use tauri::{Emitter, State};
use tokio::sync::Mutex;

use crate::state::InnerState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateDto {
    pub folder: Option<String>,
    pub language: String,
    pub folder_ok: bool,
    pub version: String,
    pub theme: String,
    pub check_updates: bool,
    pub update_repo: bool,
    pub update: Option<crate::state::UpdateInfo>,
    pub migration: Option<crate::migration::MigrationResult>,
}

fn detect_lang() -> String {
    // best effort from env/locale
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(key) {
            if v.to_lowercase().starts_with("de") { return "de".into(); }
        }
    }
    "en".into()
}

async fn folder_ok(path: &Option<std::path::PathBuf>) -> bool {
    let Some(p) = path else { return false; };
    match tokio::fs::metadata(p).await {
        Ok(m) => m.is_dir(),
        Err(_) => false,
    }
}

// Runs the GitHub update check, stores the result, and emits `update:info` (null when none).
// Mirrors main.js checkUpdates().
pub(crate) async fn run_check(app: &tauri::AppHandle, inner: &Arc<Mutex<InnerState>>, http: &reqwest::Client) {
    let (repo, current) = {
        let g = inner.lock().await;
        (
            g.update_repo.clone(),
            app.package_info().version.to_string(),
        )
    };
    let info = match repo {
        Some(repo) => crate::updates::check_for_update(http, &repo, &current).await,
        None => None,
    };
    {
        let mut g = inner.lock().await;
        g.update_info = info.clone();
    }
    let _ = app.emit("update:info", info);
}

#[tauri::command]
pub async fn get_state(state: State<'_, AppState>, app: tauri::AppHandle) -> AppResult<AppStateDto> {
    // migration attempt if needed
    let mut migration_res = None;
    {
        let mut inner = state.inner.lock().await;
        if !inner.config_path.exists() {
            let mig = crate::migration::try_migrate(&inner.config_path)?;
            if mig.status == "migrated" {
                inner.config = crate::config::load_config(&inner.config_path);
            }
            migration_res = Some(mig);
        }
    }
    let (cfg, update, update_repo) = {
        let inner = state.inner.lock().await;
        (inner.config.clone(), inner.update_info.clone(), inner.update_repo.is_some())
    };
    let lang = cfg.language.clone().unwrap_or_else(detect_lang);
    let theme = cfg.theme.clone().unwrap_or_else(|| "system".into());
    let check = cfg.check_updates.unwrap_or(true);
    Ok(AppStateDto {
        folder: cfg.folder.as_ref().map(|p| p.to_string_lossy().to_string()),
        language: lang,
        folder_ok: folder_ok(&cfg.folder).await,
        version: app.package_info().version.to_string(),
        theme,
        check_updates: check,
        update_repo,
        update,
        migration: migration_res,
    })
}

#[tauri::command]
pub async fn set_language(state: State<'_, AppState>, value: String) -> AppResult<AppStateDto> {
    let mut inner = state.inner.lock().await;
    inner.config.language = Some(if value == "de" { "de".into() } else { "en".into() });
    save_config(&inner.config_path, &inner.config)?;
    drop(inner);
    // return state
    let app = state.app.clone();
    get_state(state, app).await
}

#[tauri::command]
pub async fn set_theme(state: State<'_, AppState>, value: String) -> AppResult<AppStateDto> {
    let mut inner = state.inner.lock().await;
    let theme = if ["system","light","dark"].contains(&value.as_str()) { value } else { "system".into() };
    inner.config.theme = Some(theme);
    save_config(&inner.config_path, &inner.config)?;
    drop(inner);
    let app = state.app.clone();
    get_state(state, app).await
}

#[tauri::command]
pub async fn set_check_updates(state: State<'_, AppState>, on: bool) -> AppResult<AppStateDto> {
    {
        let mut inner = state.inner.lock().await;
        inner.config.check_updates = Some(on);
        save_config(&inner.config_path, &inner.config)?;
        if !on { inner.update_info = None; }
    }
    if on {
        let app = state.app.clone();
        let inner = state.inner.clone();
        let http = state.http.clone();
        tauri::async_runtime::spawn(async move {
            run_check(&app, &inner, &http).await;
        });
    } else {
        let _ = state.app.emit("update:info", serde_json::Value::Null);
    }
    let app = state.app.clone();
    get_state(state, app).await
}

#[tauri::command]
pub async fn open_release(state: State<'_, AppState>) -> AppResult<()> {
    let inner = state.inner.lock().await;
    if let Some(u) = &inner.update_info {
        if u.url.starts_with("https://github.com/") {
            let _ = tauri_plugin_opener::open_url(&u.url, None::<&str>);
        }
    }
    Ok(())
}
