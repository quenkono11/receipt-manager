use crate::error::AppResult;
use crate::state::Config;
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationResult {
    pub status: String, // migrated | already_configured | no_previous_configuration | migration_failed
    pub message: Option<String>,
}

fn electron_config_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if cfg!(target_os = "windows") {
        if let Ok(appdata) = std::env::var("APPDATA") {
            out.push(PathBuf::from(appdata).join("receipt-manager").join("config.json"));
        }
    } else if cfg!(target_os = "macos") {
        if let Ok(home) = std::env::var("HOME") {
            out.push(PathBuf::from(home).join("Library").join("Application Support").join("receipt-manager").join("config.json"));
        }
    } else {
        if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
            out.push(PathBuf::from(xdg).join("receipt-manager").join("config.json"));
        }
        if let Ok(home) = std::env::var("HOME") {
            out.push(PathBuf::from(home).join(".config").join("receipt-manager").join("config.json"));
        }
    }
    out
}

fn valid_lang(s: &str) -> bool { s == "en" || s == "de" }
fn valid_theme(s: &str) -> bool { s == "system" || s == "light" || s == "dark" }

pub fn try_migrate(new_config_path: &Path) -> AppResult<MigrationResult> {
    if new_config_path.exists() {
        return Ok(MigrationResult { status: "already_configured".into(), message: None });
    }
    let candidates = electron_config_candidates();
    for p in candidates {
        if !p.exists() { continue; }
        let text = match std::fs::read_to_string(&p) { Ok(t)=>t, Err(_)=> return Ok(MigrationResult{status:"migration_failed".into(), message:Some("Could not read previous configuration.".into())}) };
        let val: serde_json::Value = match serde_json::from_str(&text) { Ok(v)=>v, Err(_)=> return Ok(MigrationResult{status:"migration_failed".into(), message:Some("Previous configuration is invalid.".into())}) };
        let mut cfg = Config::default();
        if let Some(folder) = val.get("folder").and_then(|v| v.as_str()) {
            if !folder.is_empty() { cfg.folder = Some(PathBuf::from(folder)); }
        }
        if let Some(lang) = val.get("language").and_then(|v| v.as_str()) {
            if valid_lang(lang) { cfg.language = Some(lang.to_string()); } else { return Ok(MigrationResult{status:"migration_failed".into(), message:Some("Previous configuration is invalid.".into())}); }
        }
        if let Some(theme) = val.get("theme").and_then(|v| v.as_str()) {
            if valid_theme(theme) { cfg.theme = Some(theme.to_string()); } else { return Ok(MigrationResult{status:"migration_failed".into(), message:Some("Previous configuration is invalid.".into())}); }
        }
        if let Some(cu) = val.get("checkUpdates") {
            if let Some(b) = cu.as_bool() { cfg.check_updates = Some(b); }
            else { return Ok(MigrationResult{status:"migration_failed".into(), message:Some("Previous configuration is invalid.".into())}); }
        }
        if cfg.theme.is_none() { cfg.theme = Some("system".into()); }
        if cfg.check_updates.is_none() { cfg.check_updates = Some(true); }
        // preserve unknown/future fields reasonably by merging into object
        let mut out = serde_json::to_value(&cfg).unwrap_or(serde_json::json!({}));
        if let (Some(out_obj), Some(in_obj)) = (out.as_object_mut(), val.as_object()) {
            for (k,v) in in_obj {
                if !out_obj.contains_key(k) {
                    // only preserve simple unknown fields? keep reasonable ones except legacy hints we don't migrate
                    if k != "lastCurrency" && k != "lastTaxRate" {
                        out_obj.insert(k.clone(), v.clone());
                    }
                }
            }
        }
        if let Some(parent) = new_config_path.parent() { let _ = std::fs::create_dir_all(parent); }
        let tmp = new_config_path.with_extension("json.tmp");
        let data = serde_json::to_string_pretty(&out)?;
        std::fs::write(&tmp, format!("{}\n", data))?;
        std::fs::rename(&tmp, new_config_path)?;
        return Ok(MigrationResult { status: "migrated".into(), message: None });
    }
    Ok(MigrationResult { status: "no_previous_configuration".into(), message: None })
}
