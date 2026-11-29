use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::Arc;
use tauri::AppHandle;
use tokio::sync::Mutex;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub folder: Option<PathBuf>,
    pub language: Option<String>,
    pub theme: Option<String>,
    #[serde(rename = "checkUpdates")]
    pub check_updates: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub url: String,
}

pub struct InnerState {
    pub config: Config,
    pub config_path: PathBuf,
    pub update_repo: Option<String>,
    pub update_info: Option<UpdateInfo>,
    pub folder_generation: u64,
    pub watcher: Option<notify::RecommendedWatcher>,
}

pub struct AppState {
    pub inner: Arc<Mutex<InnerState>>,
    pub mutation_lock: Arc<Mutex<()>>,
    pub generation: AtomicU64,
    pub http: reqwest::Client,
    pub app: AppHandle,
}

impl AppState {
    pub fn new(app: &AppHandle) -> AppResult<Self> {
        let config_path = crate::config::config_path(app)?;
        let config = crate::config::load_config(&config_path);
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(8))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        let inner = InnerState {
            config,
            config_path,
            update_repo: crate::updates::repo_from_repository(&serde_json::Value::String(
                env!("CARGO_PKG_REPOSITORY").to_string(),
            )),
            update_info: None,
            folder_generation: 0,
            watcher: None,
        };
        Ok(Self {
            inner: Arc::new(Mutex::new(inner)),
            mutation_lock: Arc::new(Mutex::new(())),
            generation: AtomicU64::new(0),
            http,
            app: app.clone(),
        })
    }
}
