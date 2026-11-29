// Port of renderer/reports.js + the authoritative bits of renderer/format.js
// (itemAmounts, digits). Pure, synchronous, operates on receipt JSON values so it can
// be unit-tested against the Electron fixtures.
use crate::domain::money::{clamp_pct_f, rnd};
use crate::domain::receipt::receipt_totals_json;
use chrono::{Datelike, Duration, NaiveDate};
use serde_json::{json, Value};
use std::collections::BTreeMap;

// ---- date helpers (UTC-only, mirroring the JS Date.UTC logic) ----

fn to_ordinal(s: &str) -> Option<NaiveDate> {
    let t = s.get(0..10)?;
    let mut it = t.split('-');
    let y: i32 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    let d: u32 = it.next()?.parse().ok()?;
    NaiveDate::from_ymd_opt(y, m, d)
}

fn to_iso(d: NaiveDate) -> String {
    format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day())
}

fn add_days(s: &str, n: i64) -> String {
    match to_ordinal(s) {
        Some(d) => to_iso(d + Duration::days(n)),
        None => s.to_string(),
    }
}

fn month_start(y: i32, m0: i32) -> String {
    let year = y + m0.div_euclid(12);
    let month = (m0.rem_euclid(12) + 1) as u32;
    to_iso(NaiveDate::from_ymd_opt(year, month, 1).unwrap())
}

fn month_end(y: i32, m0: i32) -> String {
    let next = NaiveDate::from_ymd_opt(
        y + (m0 + 1).div_euclid(12),
        ((m0 + 1).rem_euclid(12) + 1) as u32,
        1,
    )
    .unwrap();
    to_iso(next - Duration::days(1))
}

// ISO 8601 week number.
fn iso_week(y: i32, m: u32, d: u32) -> (i32, u32) {
    let date = NaiveDate::from_ymd_opt(y, m, d).unwrap();
    let iso = date.iso_week();
    (iso.year(), iso.week())
}

// Monday of the given ISO week (Jan 4th is always in week 1).

fn period_key(date_str: &str, period: &str) -> String {
    let t = date_str.get(0..10).unwrap_or(date_str);
    let mut it = t.split('-');
    let y: i32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let m: u32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let d: u32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    match period {
        "day" => t.to_string(),
        "week" => {
            let (wy, w) = iso_week(y, m, d);
            format!("{:04}-W{:02}", wy, w)
        }
        "month" => t.get(0..7).unwrap_or(t).to_string(),
        "quarter" => format!("{}-Q{}", y, (m + 2) / 3),
        _ => y.to_string(),
    }
}

fn period_range(period: &str, anchor: &str) -> (String, String) {
    let t = anchor.get(0..10).unwrap_or(anchor);
    let mut it = t.split('-');
    let y: i32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let m: i32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    match period {
        "day" => (t.to_string(), t.to_string()),
        "week" => {
            let dow = match to_ordinal(t) {
                Some(d) => (d.weekday().num_days_from_sunday() + 6) % 7,
                None => 0,
            };
            let from = add_days(t, -(dow as i64));
            let to = add_days(&from, 6);
            (from, to)
        }
        "month" => (month_start(y, m - 1), month_end(y, m - 1)),
        "quarter" => {
            let q0 = ((m - 1) / 3) * 3;
            (month_start(y, q0), month_end(y, q0 + 2))
        }
        _ => (month_start(y, 0), month_end(y, 11)),
    }
}

fn shift_anchor(period: &str, anchor: &str, delta: i32) -> String {
    let (from, _) = period_range(period, anchor);
    let f = from.get(0..10).unwrap_or(&from).to_string();
    let mut it = f.split('-');
    let y: i32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let m: i32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    match period {
        "day" => add_days(&f, delta as i64),
        "week" => add_days(&f, 7 * delta as i64),
        "month" => month_start(y, m - 1 + delta),
        "quarter" => month_start(y, m - 1 + 3 * delta),
        _ => month_start(y + delta, 0),
    }
}

fn period_buckets(period: &str, range: &(String, String)) -> Vec<(String, String, String)> {
    // returns (key, from, to)
    let mut out = Vec::new();
    if period == "week" || period == "month" {
        let mut d = range.0.clone();
        while d <= range.1 {
            out.push((d.clone(), d.clone(), d.clone()));
            d = add_days(&d, 1);
        }
        out
    } else if period == "quarter" || period == "year" {
        let f = range.0.get(0..10).unwrap_or(&range.0).to_string();
        let mut it = f.split('-');
        let y: i32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let m: i32 = it.next().and_then(|s| s.parse().ok()).unwrap_or(1);
        let n = if period == "quarter" { 3 } else { 12 };
        for i in 0..n {
            let from = month_start(y, m - 1 + i);
            let to = month_end(y, m - 1 + i);
            let key = from.get(0..7).unwrap_or(&from).to_string();
            out.push((key, from, to));
        }
        out
    } else {
        out
    }
}

fn filter_by_date(list: &[Value], from: &str, to: &str) -> Vec<Value> {
    list.iter()
        .filter(|r| {
            let d = r
                .get("purchasedAt")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .get(0..10)
                .unwrap_or("")
                .to_string();
            (from.is_empty() || d.as_str() >= from) && (to.is_empty() || d.as_str() <= to)
        })
        .cloned()
        .collect()
}

fn by_date_cmp(a: &Value, b: &Value) -> std::cmp::Ordering {
    let pa = a.get("purchasedAt").and_then(|v| v.as_str()).unwrap_or("");
    let pb = b.get("purchasedAt").and_then(|v| v.as_str()).unwrap_or("");
    let ia = a.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let ib = b.get("id").and_then(|v| v.as_str()).unwrap_or("");
    if pa == pb {
        ia.cmp(ib)
    } else {
        pa.cmp(pb)
    }
}

fn item_line_after_item(i: &Value) -> i64 {
    let q = i.get("quantity").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let up = i.get("unitPriceMinor").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let d = i.get("discountPct").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let gross = rnd(q * up);
    rnd(gross as f64 * (100.0 - clamp_pct_f(d)) / 100.0)
}

// Amount per item after its own discount and the receipt discount, plus tax when excluded.
fn item_amounts(r: &Value) -> Vec<(String, i64)> {
    let rec_disc = r.get("discountPct").and_then(|v| v.as_f64()).map(clamp_pct_f).unwrap_or(0.0);
    let included = r.get("taxIncluded").and_then(|v| v.as_bool()).unwrap_or(false);
    let empty = vec![];
    let items = r.get("items").and_then(|v| v.as_array()).unwrap_or(&empty);
    items
        .iter()
        .map(|i| {
            let net = rnd(item_line_after_item(i) as f64 * (100.0 - rec_disc) / 100.0);
            let rate = i
                .get("taxRatePct")
                .and_then(|v| v.as_f64())
                .filter(|n| n.is_finite())
                .unwrap_or(0.0);
            let amount = if included {
                net
            } else {
                net + rnd(net as f64 * rate / 100.0)
            };
            let cat = i
                .get("category")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            (cat, amount)
        })
        .collect()
}

fn get_str<'a>(r: &'a Value, key: &str) -> &'a str {
    r.get(key).and_then(|v| v.as_str()).unwrap_or("")
}

pub fn build_report(receipts: &[Value], period: &str, anchor: &str, currency: &str) -> Value {
    let range = period_range(period, anchor);
    let in_range = filter_by_date(receipts, &range.0, &range.1);

    // currency counts
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for r in &in_range {
        *counts.entry(get_str(r, "currency").to_string()).or_insert(0) += 1;
    }
    let mut currencies: Vec<(String, usize)> = counts.into_iter().collect();
    currencies.sort_by(|a, b| b.1.cmp(&a.1)); // count desc, stable-ish

    let cur = if currencies.iter().any(|(c, _)| c.as_str() == currency) {
        currency.to_string()
    } else {
        currencies.first().map(|(c, _)| c.clone()).unwrap_or_default()
    };

    let mut mine: Vec<Value> = in_range
        .into_iter()
        .filter(|r| get_str(r, "currency") == cur.as_str())
        .collect();
    mine.sort_by(by_date_cmp);

    let mut buckets: Vec<Value> = period_buckets(period, &range)
        .into_iter()
        .map(|(key, from, to)| json!({"key": key, "from": from, "to": to, "count": 0, "totalMinor": 0}))
        .collect();

    let mut stores: BTreeMap<String, (usize, i64)> = BTreeMap::new();
    let mut categories: BTreeMap<String, (usize, i64)> = BTreeMap::new();
    let mut total_count = 0usize;
    let mut total_tax: i64 = 0;
    let mut total_sum: i64 = 0;

    for r in &mine {
        let t = receipt_totals_json(r);
        total_tax += t.tax;
        total_sum += t.total;
        total_count += 1;

        let d = get_str(r, "purchasedAt").get(0..10).unwrap_or("").to_string();
        let bucket_key = if period == "quarter" || period == "year" {
            d.get(0..7).unwrap_or(&d).to_string()
        } else {
            d.clone()
        };
        for b in buckets.iter_mut() {
            if get_str(b, "key") == bucket_key.as_str() {
                let c = b.get("count").and_then(|v| v.as_u64()).unwrap_or(0) as usize + 1;
                let tm = b.get("totalMinor").and_then(|v| v.as_i64()).unwrap_or(0) + t.total;
                b["count"] = json!(c);
                b["totalMinor"] = json!(tm);
                break;
            }
        }

        let store_name = {
            let s = r.get("store").and_then(|s| s.get("name")).and_then(|v| v.as_str()).unwrap_or("");
            if s.is_empty() { "—".to_string() } else { s.to_string() }
        };
        let e = stores.entry(store_name).or_insert((0, 0));
        e.0 += 1;
        e.1 += t.total;

        for (cat, amount) in item_amounts(r) {
            let e = categories.entry(cat).or_insert((0, 0));
            e.0 += 1;
            e.1 += amount;
        }
    }

    let prev_range = period_range(period, &shift_anchor(period, anchor, -1));
    let prev_list: Vec<Value> = filter_by_date(receipts, &prev_range.0, &prev_range.1)
        .into_iter()
        .filter(|r| get_str(r, "currency") == cur.as_str())
        .collect();
    let prev_total: i64 = prev_list
        .iter()
        .map(|r| receipt_totals_json(r).total)
        .sum();

    let by_store: Vec<Value> = {
        let mut v: Vec<(String, usize, i64)> =
            stores.into_iter().map(|(n, (c, t))| (n, c, t)).collect();
        v.sort_by(|a, b| b.2.cmp(&a.2));
        v.into_iter()
            .map(|(name, count, total)| json!({"name": name, "count": count, "totalMinor": total}))
            .collect()
    };

    let has_named_category = categories.keys().any(|k| !k.is_empty());
    let by_category: Vec<Value> = if has_named_category {
        let mut v: Vec<(String, usize, i64)> =
            categories.into_iter().map(|(n, (c, t))| (n, c, t)).collect();
        v.sort_by(|a, b| b.2.cmp(&a.2));
        v.into_iter()
            .map(|(name, count, total)| json!({"name": name, "count": count, "totalMinor": total}))
            .collect()
    } else {
        vec![]
    };

    let average = if total_count > 0 {
        (total_sum as f64 / total_count as f64).round() as i64
    } else {
        0
    };

    let currencies_json: Vec<Value> = currencies
        .iter()
        .map(|(code, count)| json!({"code": code, "count": count}))
        .collect();

    let key = period_key(&range.0, period);

    json!({
        "range": {"from": range.0, "to": range.1},
        "key": key,
        "currencies": currencies_json,
        "currency": cur,
        "totals": {"count": total_count, "taxMinor": total_tax, "totalMinor": total_sum},
        "average": average,
        "buckets": buckets,
        "receipts": mine,
        "previous": {
            "range": {"from": prev_range.0, "to": prev_range.1},
            "count": prev_list.len(),
            "totalMinor": prev_total,
        },
        "byStore": by_store,
        "byCategory": by_category,
    })
}

// One row per receipt. lang 'de' -> ';' separated with decimal comma; otherwise ',' and '.'.
pub fn receipts_to_csv(receipts: &[Value], cur: &str, digit_count: u32, lang: &str, headers: &[String]) -> String {
    let sep = if lang == "de" { ';' } else { ',' };
    let num = |minor: i64| -> String {
        let d = digit_count as usize;
        let s = format!("{:.*}", d, minor as f64 / 10f64.powi(d as i32));
        if lang == "de" { s.replace('.', ",") } else { s }
    };
    let cell = |v: &str| -> String {
        if v.contains(sep) || v.contains('"') || v.contains('\r') || v.contains('\n') {
            format!("\"{}\"", v.replace('"', "\"\""))
        } else {
            v.to_string()
        }
    };
    let mut lines: Vec<String> = Vec::new();
    lines.push(headers.iter().map(|h| cell(h)).collect::<Vec<_>>().join(&sep.to_string()));
    for r in receipts {
        let t = receipt_totals_json(r);
        let purchased = get_str(r, "purchasedAt").replace('T', " ");
        let store = r.get("store");
        let name = store.and_then(|s| s.get("name")).and_then(|v| v.as_str()).unwrap_or("");
        let loc = store.and_then(|s| s.get("location")).and_then(|v| v.as_str()).unwrap_or("");
        let id = get_str(r, "id");
        let row = [
            id.to_string(),
            purchased,
            name.to_string(),
            loc.to_string(),
            num(t.tax),
            num(t.total),
            cur.to_string(),
        ];
        lines.push(row.iter().map(|c| cell(c)).collect::<Vec<_>>().join(&sep.to_string()));
    }
    format!("\u{FEFF}{}\r\n", lines.join("\r\n"))
}

// Convenience for tests/tools: expose period_key/shift/range for external checks.
pub fn debug_period_key(date_str: &str, period: &str) -> String {
    period_key(date_str, period)
}