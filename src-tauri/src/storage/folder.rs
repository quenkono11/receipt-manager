use crate::domain::numbering;
use crate::domain::receipt::{self};
use crate::error::{msg, AppResult};
use crate::storage::json::write_json_atomic;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use tokio::fs;

pub const STORES_FILE: &str = "stores.json";
pub const CATEGORIES_FILE: &str = "categories.json";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Problem {
    pub file: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RefreshResult {
    pub receipts: Vec<Value>,
    pub problems: Vec<Problem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub migrated: usize,
    pub writes: usize,
}

#[derive(Debug, Clone)]
struct Entry {
    file: String,
    receipt: Value,
    migrated: bool,
}

pub fn is_special(name: &str) -> bool {
    name == STORES_FILE || name == CATEGORIES_FILE
}

async fn scan(dir: &Path) -> (Vec<Entry>, Vec<Problem>, Option<String>) {
    let mut entries = Vec::new();
    let mut problems = Vec::new();
    let mut rd = match fs::read_dir(dir).await {
        Ok(r) => r,
        Err(e) => return (entries, problems, Some(e.kind().to_string())),
    };
    loop {
        let entry = match rd.next_entry().await {
            Ok(Some(e)) => e,
            Ok(None) => break,
            Err(e) => return (entries, problems, Some(e.kind().to_string())),
        };
        let file_name = match entry.file_name().into_string() {
            Ok(s) => s,
            Err(_) => continue,
        };
        if !file_name.to_lowercase().ends_with(".json") || is_special(&file_name) { continue; }
        let path = dir.join(&file_name);
        let text = match fs::read_to_string(&path).await {
            Ok(t) => t,
            Err(e) => { problems.push(Problem { file: file_name, message: e.to_string() }); continue; }
        };
        let data: Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => { problems.push(Problem { file: file_name, message: e.to_string() }); continue; }
        };
        if let Some(err) = receipt::validate_receipt(&data) {
            problems.push(Problem { file: file_name, message: err });
            continue;
        }
        let (receipt_v, migrated) = receipt::migrate(&data);
        entries.push(Entry { file: file_name, receipt: receipt_v, migrated });
    }
    (entries, problems, None)
}

fn dedupe(entries: Vec<Entry>) -> (Vec<Entry>, Vec<Entry>) {
    let mut groups: HashMap<String, Vec<Entry>> = HashMap::new();
    for e in entries {
        let key = e.receipt.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
        groups.entry(key).or_default().push(e);
    }
    let mut keep = Vec::new();
    let mut stale = Vec::new();
    for (_k, mut list) in groups {
        list.sort_by(|a, b| {
            let ua = a.receipt.get("updatedAt").and_then(|v| v.as_str()).unwrap_or("");
            let ub = b.receipt.get("updatedAt").and_then(|v| v.as_str()).unwrap_or("");
            let ua_cmp = ub.cmp(ua); // desc by updatedAt? JS: if ua!=ub return ua<ub?1:-1
            if ua != ub { return ua_cmp; }
            let a_id = a.receipt.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let a_key = a.receipt.get("key").and_then(|v| v.as_str()).unwrap_or("");
            let b_id = b.receipt.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let b_key = b.receipt.get("key").and_then(|v| v.as_str()).unwrap_or("");
            let a_canonical = numbering::file_name_for(a_id, a_key);
            let b_canonical = numbering::file_name_for(b_id, b_key);
            let ca = if a.file == a_canonical { 0 } else { 1 };
            let cb = if b.file == b_canonical { 0 } else { 1 };
            ca.cmp(&cb).then_with(|| a.file.cmp(&b.file))
        });
        if let Some(first) = list.first().cloned() {
            keep.push(first);
        }
        if list.len() > 1 {
            stale.extend(list.into_iter().skip(1));
        }
    }
    (keep, stale)
}

pub async fn refresh(dir: &Path) -> AppResult<RefreshResult> {
    let (entries, problems, error) = scan(dir).await;
    if let Some(err) = error {
        return Ok(RefreshResult { receipts: vec![], problems, error: Some(err), migrated: 0, writes: 0 });
    }
    let (keep, stale) = dedupe(entries);
    // build Receipt structs for planning
    let mut plan_receipts: Vec<crate::domain::receipt::Receipt> = Vec::new();
    for e in &keep {
        if let Ok(r) = serde_json::from_value::<crate::domain::receipt::Receipt>(e.receipt.clone()) {
            plan_receipts.push(r);
        }
    }
    let plan = numbering::plan_numbers(&plan_receipts).map_err(msg)?;
    let mut receipts_out = Vec::new();
    let mut writes: Vec<(String, Value)> = Vec::new();
    let mut old_files: HashSet<String> = stale.iter().map(|e| e.file.clone()).collect();
    let mut migrated_count = 0usize;
    for e in keep {
        let key = e.receipt.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let Some(p) = plan.get(&key) else { continue; };
        let mut next = e.receipt.clone();
        if let Some(obj) = next.as_object_mut() {
            obj.insert("id".into(), Value::String(p.id.clone()));
        }
        if e.migrated { migrated_count += 1; }
        let cur_id = e.receipt.get("id").and_then(|v| v.as_str()).unwrap_or("");
        if e.migrated || cur_id != p.id || e.file != p.file {
            writes.push((p.file.clone(), next.clone()));
            if e.file != p.file { old_files.insert(e.file.clone()); }
        }
        receipts_out.push(next);
    }
    // write first
    for (file, data) in &writes {
        write_json_atomic(&dir.join(file), data).await?;
    }
    let targets: HashSet<String> = writes.iter().map(|(f,_)| f.clone()).collect();
    let mut deleted = 0usize;
    for f in &old_files {
        if targets.contains(f) { continue; }
        if fs::remove_file(dir.join(f)).await.is_ok() { deleted += 1; }
    }
    Ok(RefreshResult {
        receipts: receipts_out,
        problems,
        error: None,
        migrated: migrated_count,
        writes: writes.len() + deleted,
    })
}

pub async fn save_receipt(dir: &Path, input: Value, existing_key: Option<String>) -> AppResult<Value> {
    let refreshed = refresh(dir).await?;
    let receipts = refreshed.receipts;
    let mut prev: Option<Value> = None;
    let key = if let Some(ek) = existing_key {
        prev = receipts.iter().find(|r| r.get("key").and_then(|v| v.as_str()) == Some(ek.as_str())).cloned();
        if prev.is_none() { return Err(msg("receipt no longer exists")); }
        ek
    } else {
        let taken: HashSet<String> = receipts.iter().filter_map(|r| r.get("key").and_then(|v| v.as_str()).map(|s| s.to_string())).collect();
        numbering::new_key(&taken).map_err(msg)?
    };
    let date = input.get("purchasedAt").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if date.len() < 10 || !date.as_bytes()[0..4].iter().all(|c| c.is_ascii_digit()) || date.as_bytes().get(4) != Some(&b'-') || date.as_bytes().get(7) != Some(&b'-') {
        return Err(msg("invalid purchase date"));
    }
    let id = if let Some(p) = &prev { p.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string() } else { numbering::format_id(&date[0..4], 99999) };
    let receipt = receipt::sanitize_receipt(&input, &id, &key, prev.as_ref(), true);
    write_json_atomic(&dir.join(numbering::file_name_for(&id, &key)), &receipt).await?;
    let after = refresh(dir).await?;
    Ok(after.receipts.into_iter().find(|r| r.get("key").and_then(|v| v.as_str()) == Some(key.as_str())).unwrap_or(receipt))
}

pub async fn delete_receipt(dir: &Path, key: &str) -> AppResult<()> {
    if !numbering::is_key(key) { return Err(msg("invalid key")); }
    let (entries, _, _) = scan(dir).await;
    for e in entries.into_iter().filter(|e| e.receipt.get("key").and_then(|v| v.as_str()) == Some(key)) {
        let _ = fs::remove_file(dir.join(e.file)).await;
    }
    refresh(dir).await?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub imported: usize,
    pub updated: usize,
    pub duplicates: usize,
    pub invalid: usize,
}

pub async fn import_files(dir: &Path, files: Vec<String>) -> AppResult<ImportResult> {
    let mut out = ImportResult::default();
    let refreshed = refresh(dir).await?;
    let mut by_key: HashMap<String, Value> = HashMap::new();
    for r in refreshed.receipts {
        if let Some(k) = r.get("key").and_then(|v| v.as_str()) {
            by_key.insert(k.to_string(), r);
        }
    }
    for file in files {
        let text = match fs::read_to_string(&file).await { Ok(t)=>t, Err(_)=>{ out.invalid+=1; continue; } };
        let raw: Value = match serde_json::from_str(&text) { Ok(v)=>v, Err(_)=>{ out.invalid+=1; continue; } };
        if receipt::validate_receipt(&raw).is_some() { out.invalid += 1; continue; }
        let (mut data, _) = receipt::migrate(&raw);
        let dkey = data.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if let Some(existing) = by_key.get(&dkey).cloned() {
            let e_created = existing.get("createdAt").and_then(|v| v.as_str()).unwrap_or("");
            let d_created = data.get("createdAt").and_then(|v| v.as_str()).unwrap_or("");
            if !e_created.is_empty() && e_created == d_created {
                let d_upd = data.get("updatedAt").and_then(|v| v.as_str()).unwrap_or("");
                let e_upd = existing.get("updatedAt").and_then(|v| v.as_str()).unwrap_or("");
                if d_upd > e_upd {
                    let id = data.get("id").and_then(|v| v.as_str()).unwrap_or("");
                    write_json_atomic(&dir.join(numbering::file_name_for(id, &dkey)), &data).await?;
                    by_key.insert(dkey.clone(), data);
                    out.updated += 1;
                } else {
                    out.duplicates += 1;
                }
                continue;
            } else {
                let taken: HashSet<String> = by_key.keys().cloned().collect();
                let newk = numbering::new_key(&taken).map_err(msg)?;
                if let Some(obj) = data.as_object_mut() { obj.insert("key".into(), Value::String(newk.clone())); }
            }
        }
        let key = data.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let id = data.get("id").and_then(|v| v.as_str()).unwrap_or("REC-0000-99999");
        by_key.insert(key.clone(), data.clone());
        write_json_atomic(&dir.join(numbering::file_name_for(id, &key)), &data).await?;
        out.imported += 1;
    }
    refresh(dir).await?;
    Ok(out)
}

pub fn is_receipt_file_name(n: &str) -> bool {
    receipt::is_receipt_file_name(n) || n == STORES_FILE || n == CATEGORIES_FILE
}
