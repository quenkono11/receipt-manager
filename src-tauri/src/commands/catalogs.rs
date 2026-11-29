use crate::error::AppResult;
use crate::state::AppState;
use crate::storage::folder::{CATEGORIES_FILE, STORES_FILE};
use crate::storage::json::write_json_atomic;
use rand::RngCore;
use serde_json::Value;
use tauri::State;

async fn read_list(folder: &std::path::Path, file: &str, key: &str) -> Vec<Value> {
    let path = folder.join(file);
    let Ok(text) = tokio::fs::read_to_string(&path).await else { return vec![]; };
    let Ok(data) = serde_json::from_str::<Value>(&text) else { return vec![]; };
    data.get(key).and_then(|v| v.as_array()).cloned().unwrap_or_default()
        .into_iter().filter(|x| x.get("id").and_then(|v| v.as_str()).is_some() && x.get("name").and_then(|v| v.as_str()).is_some()).collect()
}

fn rand_id(prefix: &str) -> String {
    let mut b = [0u8; 5];
    rand::thread_rng().fill_bytes(&mut b);
    format!("{}_{}", prefix, hex::encode(b))
}

#[tauri::command]
pub async fn list_stores(state: State<'_, AppState>) -> AppResult<Vec<Value>> {
    let folder = { state.inner.lock().await.config.folder.clone() };
    let Some(dir) = folder else { return Ok(vec![]); };
    Ok(read_list(&dir, STORES_FILE, "stores").await)
}

#[tauri::command]
pub async fn upsert_store(state: State<'_, AppState>, store: Value) -> AppResult<Vec<Value>> {
    let folder = { state.inner.lock().await.config.folder.clone() }.ok_or_else(|| crate::error::msg("no folder"))?;
    let mut stores = read_list(&folder, STORES_FILE, "stores").await;
    let name = store.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let location = store.get("location").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if !name.is_empty() {
        if let Some(id) = store.get("id").and_then(|v| v.as_str()) {
            if let Some(s) = stores.iter_mut().find(|x| x.get("id").and_then(|v| v.as_str()) == Some(id)) {
                if let Some(obj) = s.as_object_mut() {
                    obj.insert("name".into(), Value::String(name.clone()));
                    obj.insert("location".into(), Value::String(location.clone()));
                }
            }
        } else {
            let exists = stores.iter().any(|s| s.get("name").and_then(|v| v.as_str()).unwrap_or("").eq_ignore_ascii_case(&name) && s.get("location").and_then(|v| v.as_str()).unwrap_or("").eq_ignore_ascii_case(&location));
            if !exists {
                stores.push(serde_json::json!({"id": rand_id("s"), "name": name, "location": location}));
            }
        }
    }
    stores.sort_by(|a,b| a.get("name").and_then(|v|v.as_str()).unwrap_or("").cmp(b.get("name").and_then(|v|v.as_str()).unwrap_or("")));
    write_json_atomic(&folder.join(STORES_FILE), &serde_json::json!({"schemaVersion":1, "stores": stores})).await?;
    Ok(stores)
}

#[tauri::command]
pub async fn delete_store(state: State<'_, AppState>, id: String) -> AppResult<Vec<Value>> {
    let folder = { state.inner.lock().await.config.folder.clone() }.ok_or_else(|| crate::error::msg("no folder"))?;
    let mut stores = read_list(&folder, STORES_FILE, "stores").await;
    stores.retain(|s| s.get("id").and_then(|v| v.as_str()) != Some(id.as_str()));
    write_json_atomic(&folder.join(STORES_FILE), &serde_json::json!({"schemaVersion":1, "stores": stores})).await?;
    Ok(stores)
}

#[tauri::command]
pub async fn list_categories(state: State<'_, AppState>) -> AppResult<Vec<Value>> {
    let folder = { state.inner.lock().await.config.folder.clone() };
    let Some(dir) = folder else { return Ok(vec![]); };
    Ok(read_list(&dir, CATEGORIES_FILE, "categories").await)
}

#[tauri::command]
pub async fn upsert_category(state: State<'_, AppState>, cat: Value) -> AppResult<Vec<Value>> {
    let folder = { state.inner.lock().await.config.folder.clone() }.ok_or_else(|| crate::error::msg("no folder"))?;
    let mut categories = read_list(&folder, CATEGORIES_FILE, "categories").await;
    let name = cat.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if !name.is_empty() {
        if let Some(id) = cat.get("id").and_then(|v| v.as_str()) {
            if let Some(c) = categories.iter_mut().find(|x| x.get("id").and_then(|v| v.as_str()) == Some(id)) {
                if let Some(obj) = c.as_object_mut() { obj.insert("name".into(), Value::String(name.clone())); }
            }
        } else {
            let exists = categories.iter().any(|c| c.get("name").and_then(|v| v.as_str()).unwrap_or("").eq_ignore_ascii_case(&name));
            if !exists { categories.push(serde_json::json!({"id": rand_id("c"), "name": name})); }
        }
    }
    categories.sort_by(|a,b| a.get("name").and_then(|v|v.as_str()).unwrap_or("").cmp(b.get("name").and_then(|v|v.as_str()).unwrap_or("")));
    write_json_atomic(&folder.join(CATEGORIES_FILE), &serde_json::json!({"schemaVersion":1, "categories": categories})).await?;
    Ok(categories)
}

#[tauri::command]
pub async fn delete_category(state: State<'_, AppState>, id: String) -> AppResult<Vec<Value>> {
    let folder = { state.inner.lock().await.config.folder.clone() }.ok_or_else(|| crate::error::msg("no folder"))?;
    let mut categories = read_list(&folder, CATEGORIES_FILE, "categories").await;
    categories.retain(|c| c.get("id").and_then(|v| v.as_str()) != Some(id.as_str()));
    write_json_atomic(&folder.join(CATEGORIES_FILE), &serde_json::json!({"schemaVersion":1, "categories": categories})).await?;
    Ok(categories)
}
