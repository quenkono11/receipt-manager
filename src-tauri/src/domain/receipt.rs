use crate::domain::money::{clamp_pct_f, rnd, val_num_f64};
use crate::domain::numbering;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const SCHEMA_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Store {
    pub name: String,
    pub location: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct ItemInput {
    pub name: String,
    pub category: Option<String>,
    pub quantity: f64,
    pub unit_price_minor: f64,
    pub discount_pct: f64,
    pub tax_rate_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Item {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    pub quantity: f64,
    pub unit_price_minor: i64,
    pub discount_pct: f64,
    #[serde(default)]
    pub tax_rate_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Receipt {
    pub schema_version: u32,
    pub id: String,
    pub key: String,
    pub store: Store,
    pub purchased_at: String,
    pub currency: String,
    pub items: Vec<Item>,
    pub discount_pct: f64,
    pub tax_included: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legacy_tax_minor: Option<i64>,
    pub tax_minor: i64,
    pub total_minor: i64,
    pub notes: String,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TaxByRate {
    pub rate: f64,
    pub base: i64,
    pub tax: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub subtotal: i64,
    pub item_discount: i64,
    pub receipt_discount: i64,
    pub tax_by_rate: Vec<TaxByRate>,
    pub legacy_tax: i64,
    pub tax: i64,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ItemLine {
    pub gross: i64,
    pub after_item: i64,
    #[serde(rename = "afterItem")]
    pub after_item_alias: i64,
}

pub fn item_line_qty_price_discount(quantity: f64, unit_price_minor: f64, discount_pct: f64) -> (i64, i64) {
    let gross = rnd(num_f64_f(quantity) * num_f64_f(unit_price_minor));
    let after_item = rnd(gross as f64 * (100.0 - clamp_pct_f(discount_pct)) / 100.0);
    (gross, after_item)
}

fn num_f64_f(v: f64) -> f64 { if v.is_finite() { v } else { 0.0 } }

pub fn item_line_json(i: &Value) -> serde_json::Map<String, Value> {
    let q = i.get("quantity").map(val_num_f64).unwrap_or(0.0);
    let up = i.get("unitPriceMinor").map(val_num_f64).unwrap_or(0.0);
    let d = i.get("discountPct").map(val_num_f64).unwrap_or(0.0);
    let (gross, after_item) = item_line_qty_price_discount(q, up, d);
    let mut m = serde_json::Map::new();
    m.insert("gross".into(), Value::from(gross));
    m.insert("afterItem".into(), Value::from(after_item));
    m
}

pub fn receipt_totals_json(r: &Value) -> Totals {
    let included = r.get("taxIncluded").and_then(|v| v.as_bool()).unwrap_or(false);
    let rec_disc = r.get("discountPct").map(val_num_f64).map(clamp_pct_f).unwrap_or(0.0);
    let mut subtotal: i64 = 0;
    let mut item_discount: i64 = 0;
    let mut receipt_discount: i64 = 0;
    let mut groups: BTreeMap<String, (f64, i64)> = BTreeMap::new(); // key string of rate for stable order by numeric
    let empty = vec![];
    let items = r.get("items").and_then(|v| v.as_array()).unwrap_or(&empty);
    for i in items {
        let q = i.get("quantity").map(val_num_f64).unwrap_or(0.0);
        let up = i.get("unitPriceMinor").map(val_num_f64).unwrap_or(0.0);
        let d = i.get("discountPct").map(val_num_f64).unwrap_or(0.0);
        let (gross, after_item) = item_line_qty_price_discount(q, up, d);
        let net = rnd(after_item as f64 * (100.0 - rec_disc) / 100.0);
        subtotal += gross;
        item_discount += gross - after_item;
        receipt_discount += after_item - net;
        let rate = i.get("taxRatePct").and_then(|v| match v {
            Value::Null => None,
            Value::Number(n) => n.as_f64(),
            Value::String(s) if s.is_empty() => None,
            Value::String(s) => s.parse::<f64>().ok(),
            _ => None,
        }).filter(|n| n.is_finite()).unwrap_or(0.0);
        let key = format_rate_key(rate);
        let entry = groups.entry(key).or_insert((rate, 0));
        entry.1 += net;
    }
    let mut tax_by_rate: Vec<TaxByRate> = groups.into_values().map(|(rate, base)| {
        let tax = if included {
            rnd(base as f64 * rate / (100.0 + rate))
        } else {
            rnd(base as f64 * rate / 100.0)
        };
        TaxByRate { rate, base, tax }
    }).collect();
    tax_by_rate.sort_by(|a,b| a.rate.partial_cmp(&b.rate).unwrap_or(std::cmp::Ordering::Equal));

    let legacy_tax = r.get("legacyTaxMinor").map(val_num_f64).unwrap_or(0.0);
    let legacy_tax = (rnd(legacy_tax)).max(0);
    let base_sum: i64 = tax_by_rate.iter().map(|g| g.base).sum();
    let tax_sum: i64 = tax_by_rate.iter().map(|g| g.tax).sum::<i64>() + legacy_tax;
    let total = base_sum + if included { 0 } else { tax_sum };
    Totals {
        subtotal,
        item_discount,
        receipt_discount,
        tax_by_rate,
        legacy_tax,
        tax: tax_sum,
        total,
    }
}

fn format_rate_key(r: f64) -> String {
    // stable enough: use debug-like but normalized; grouping sorted by numeric later via collected values sort
    format!("{}", r)
}

pub fn validate_receipt(r: &Value) -> Option<String> {
    let obj = match r.as_object() {
        Some(o) => o,
        None => return Some("not a receipt object".into()),
    };
    let id = obj.get("id").and_then(|v| v.as_str()).unwrap_or("");
    if !regex_like_id(id) { return Some("invalid or missing id".into()); }
    let purchased = obj.get("purchasedAt").and_then(|v| v.as_str()).unwrap_or("");
    if !regex_like_date(purchased) { return Some("invalid or missing purchasedAt".into()); }
    let currency = obj.get("currency").and_then(|v| v.as_str()).unwrap_or("");
    if currency.is_empty() { return Some("invalid or missing currency".into()); }
    let items = match obj.get("items").and_then(|v| v.as_array()) {
        Some(a) => a,
        None => return Some("items must be a list".into()),
    };
    for i in items {
        let Some(io) = i.as_object() else { return Some("an item has an invalid quantity or price".into()); };
        let q_ok = io.get("quantity").map(js_num_finite).unwrap_or(false);
        let p_ok = io.get("unitPriceMinor").map(js_num_finite).unwrap_or(false);
        if !q_ok || !p_ok { return Some("an item has an invalid quantity or price".into()); }
    }
    if let Some(t) = obj.get("taxMinor") {
        if !js_num_finite(t) { return Some("invalid taxMinor".into()); }
    }
    if let Some(k) = obj.get("key") {
        let ks = match k { Value::String(s) => s.clone(), _ => k.to_string() };
        if !numbering::is_key(&ks) { return Some("invalid key".into()); }
    }
    None
}

// Mimics JS Number.isFinite(Number(v)): true only when coercion yields a finite number.
fn js_num_finite(v: &Value) -> bool {
    match v {
        Value::Number(n) => n.as_f64().map(|f| f.is_finite()).unwrap_or(false),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                true // Number('') === 0
            } else {
                t.parse::<f64>().map(|f| f.is_finite()).unwrap_or(false)
            }
        }
        Value::Bool(_) => true, // Number(true/false) === 1/0
        Value::Null => true,    // Number(null) === 0
        _ => false,             // arrays/objects -> NaN
    }
}

fn regex_like_id(id: &str) -> bool {
    // ^REC-(\d{4})-(\d{5})$
    let b = id.as_bytes();
    if b.len() != 14 { return false; }
    if &b[0..4] != b"REC-" { return false; }
    if &b[8..9] != b"-" { return false; }
    b[4..8].iter().all(|c| c.is_ascii_digit()) && b[9..14].iter().all(|c| c.is_ascii_digit())
}

fn regex_like_date(s: &str) -> bool {
    // ^\d{4}-\d{2}-\d{2}
    let b = s.as_bytes();
    if b.len() < 10 { return false; }
    b[0..4].iter().all(|c| c.is_ascii_digit()) && b[4]==b'-' && b[5..7].iter().all(|c| c.is_ascii_digit()) && b[7]==b'-' && b[8..10].iter().all(|c| c.is_ascii_digit())
}

pub fn is_receipt_file_name(n: &str) -> bool {
    // ^REC-\d{4}-\d{5}(?:_[0-9a-f]{8})?\.json$ or stores/categories handled by caller
    if !n.ends_with(".json") { return false; }
    let base = &n[..n.len()-5];
    // REC-YYYY-NNNNN or REC-YYYY-NNNNN_xxxxxxxx
    if base.len() == 14 { return regex_like_id(base); }
    if base.len() == 23 {
        return regex_like_id(&base[0..14]) && base.as_bytes()[14] == b'_' && numbering::is_key(&base[15..23]);
    }
    false
}

fn now_iso() -> String {
    // simple ISO8601 UTC; matches JS toISOString format closely enough for storage
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

pub fn sanitize_receipt(input: &Value, id: &str, key: &str, prev: Option<&Value>, touch: bool) -> Value {
    let now = now_iso();
    let mut items_out: Vec<Value> = Vec::new();
    if let Some(arr) = input.get("items").and_then(|v| v.as_array()) {
        for i in arr {
            let name = i.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let category_raw = i.get("category").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let category_trim: String = category_raw.chars().take(60).collect();
            let quantity = {
                let q = i.get("quantity").map(val_num_f64).unwrap_or(0.0);
                if q > 0.0 { q } else { 1.0 }
            };
            let unit_price_minor = rnd(i.get("unitPriceMinor").map(val_num_f64).unwrap_or(0.0));
            let discount_pct = i.get("discountPct").map(val_num_f64).map(clamp_pct_f).unwrap_or(0.0);
            let tax_rate_pct = i.get("taxRatePct").and_then(|v| match v {
                Value::Null => None,
                Value::String(s) if s.is_empty() => None,
                Value::Number(n) => n.as_f64(),
                Value::String(s) => s.parse::<f64>().ok(),
                _ => None,
            }).filter(|n| n.is_finite()).map(clamp_pct_f);

            if name.is_empty() && unit_price_minor == 0 { continue; }
            let mut item = serde_json::Map::new();
            item.insert("name".into(), Value::String(name.clone()));
            if !category_trim.is_empty() {
                item.insert("category".into(), Value::String(category_trim));
            }
            // keep quantity as number; JS keeps as Number (can be float like 3.25)
            if (quantity - (quantity as i64 as f64)).abs() < f64::EPSILON {
                item.insert("quantity".into(), Value::from(quantity as i64));
            } else {
                item.insert("quantity".into(), serde_json::Number::from_f64(quantity).map(Value::Number).unwrap_or(Value::from(quantity as i64)));
            }
            item.insert("unitPriceMinor".into(), Value::from(unit_price_minor));
            // discountPct/taxRatePct stored as numbers (can be float like 33.3)
            insert_num(&mut item, "discountPct", discount_pct);
            match tax_rate_pct {
                Some(v) => insert_num(&mut item, "taxRatePct", v),
                None => { item.insert("taxRatePct".into(), Value::Null); }
            }
            items_out.push(Value::Object(item));
        }
    }
    let store_name = input.get("store").and_then(|s| s.get("name")).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let store_loc = input.get("store").and_then(|s| s.get("location")).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let purchased_at = input.get("purchasedAt").and_then(|v| v.as_str()).unwrap_or("").chars().take(16).collect::<String>();
    let currency = input.get("currency").and_then(|v| v.as_str()).unwrap_or("EUR").trim().to_uppercase();
    let discount_pct = input.get("discountPct").map(val_num_f64).map(clamp_pct_f).unwrap_or(0.0);
    let tax_included = input.get("taxIncluded").and_then(|v| v.as_bool()).unwrap_or(false);

    let legacy_raw = input.get("legacyTaxMinor").map(val_num_f64).unwrap_or(0.0);
    let legacy = (rnd(legacy_raw)).max(0);

    let mut receipt = serde_json::Map::new();
    receipt.insert("schemaVersion".into(), Value::from(SCHEMA_VERSION));
    receipt.insert("id".into(), Value::String(id.to_string()));
    receipt.insert("key".into(), Value::String(key.to_string()));
    let mut store = serde_json::Map::new();
    store.insert("name".into(), Value::String(store_name));
    store.insert("location".into(), Value::String(store_loc));
    receipt.insert("store".into(), Value::Object(store));
    receipt.insert("purchasedAt".into(), Value::String(purchased_at));
    receipt.insert("currency".into(), Value::String(currency));
    receipt.insert("items".into(), Value::Array(items_out));
    insert_num(&mut receipt, "discountPct", discount_pct);
    receipt.insert("taxIncluded".into(), Value::Bool(tax_included));
    if legacy > 0 {
        receipt.insert("legacyTaxMinor".into(), Value::from(legacy));
    }
    let receipt_val = Value::Object(receipt.clone());
    let t = receipt_totals_json(&receipt_val);
    receipt.insert("taxMinor".into(), Value::from(t.tax));
    receipt.insert("totalMinor".into(), Value::from(t.total));
    let notes = input.get("notes").and_then(|v| v.as_str()).unwrap_or("").to_string();
    receipt.insert("notes".into(), Value::String(notes));
    let created = prev.and_then(|p| p.get("createdAt")).and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or_else(|| now.clone());
    receipt.insert("createdAt".into(), Value::String(created));
    let updated = if !touch {
        prev.and_then(|p| p.get("updatedAt")).and_then(|v| v.as_str()).map(|s| s.to_string()).unwrap_or(now)
    } else { now };
    receipt.insert("updatedAt".into(), Value::String(updated));

    Value::Object(receipt)
}

fn insert_num(map: &mut serde_json::Map<String, Value>, key: &str, v: f64) {
    if (v - (v as i64 as f64)).abs() < 1e-12 {
        map.insert(key.into(), Value::from(v as i64));
    } else if let Some(n) = serde_json::Number::from_f64(v) {
        map.insert(key.into(), Value::Number(n));
    } else {
        map.insert(key.into(), Value::from(v as i64));
    }
}

pub fn migrate(data: &Value) -> (Value, bool) {
    let schema = data.get("schemaVersion").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
    let key_val = data.get("key").and_then(|v| v.as_str()).unwrap_or("");
    if schema >= 2 && numbering::is_key(key_val) {
        return (data.clone(), false);
    }
    let key = if numbering::is_key(key_val) {
        key_val.to_string()
    } else {
        let created = data.get("createdAt").and_then(|v| v.as_str());
        let id = data.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let purchased = data.get("purchasedAt").and_then(|v| v.as_str()).unwrap_or("");
        numbering::derive_key(created, id, purchased)
    };
    let legacy = if schema >= 2 {
        data.get("legacyTaxMinor").map(val_num_f64).unwrap_or(0.0)
    } else {
        data.get("taxMinor").map(val_num_f64).unwrap_or(0.0)
    };
    let mut input = data.clone();
    if let Some(obj) = input.as_object_mut() {
        obj.insert("legacyTaxMinor".into(), Value::from(rnd(legacy)));
    }
    let id = data.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let receipt = sanitize_receipt(&input, &id, &key, Some(data), false);
    (receipt, true)
}
