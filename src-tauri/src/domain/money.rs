
pub fn num(v: Option<&serde_json::Value>) -> f64 {
    match v {
        Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(serde_json::Value::String(s)) => s.parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

pub fn num_f(v: f64) -> f64 {
    if v.is_finite() { v } else { 0.0 }
}

pub fn rnd(x: f64) -> i64 {
    let _v = (x * 1_000_000.0).round() / 1_000_000.0; // toFixed(6) equivalent for typical values
    // JS: Number(x.toFixed(6)) then round half away from zero
    let s = format!("{:.6}", x);
    let v: f64 = s.parse().unwrap_or(x);
    if v < 0.0 {
        -(-v).round() as i64
    } else {
        v.round() as i64
    }
}

pub fn pct_or_null(v: Option<&serde_json::Value>) -> Option<f64> {
    match v {
        None => None,
        Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::String(s)) if s.is_empty() => None,
        Some(x) => {
            let n = match x {
                serde_json::Value::Number(n) => n.as_f64(),
                serde_json::Value::String(s) => s.parse::<f64>().ok(),
                _ => None,
            }?;
            if n.is_finite() { Some(n) } else { None }
        }
    }
}

pub fn clamp_pct(v: Option<&serde_json::Value>) -> f64 {
    let n = match v {
        None => 0.0,
        Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(serde_json::Value::String(s)) => s.parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    };
    if n.is_finite() {
        n.min(100.0).max(0.0)
    } else {
        0.0
    }
}

pub fn clamp_pct_f(n: f64) -> f64 {
    if n.is_finite() { n.min(100.0).max(0.0) } else { 0.0 }
}

pub fn pct_or_null_f(n: Option<f64>) -> Option<f64> {
    n.filter(|v| v.is_finite())
}

pub fn num_i64(v: Option<&serde_json::Value>) -> i64 {
    match v {
        Some(serde_json::Value::Number(n)) => n.as_i64().unwrap_or_else(|| n.as_f64().unwrap_or(0.0) as i64),
        Some(serde_json::Value::String(s)) => s.parse::<f64>().unwrap_or(0.0) as i64,
        _ => 0,
    }
}

pub fn num_f64(v: Option<&serde_json::Value>) -> f64 {
    match v {
        Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(serde_json::Value::String(s)) => s.parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

pub fn val_num_f64(v: &serde_json::Value) -> f64 {
    match v {
        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0),
        serde_json::Value::String(s) => s.parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

pub fn val_i64(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Number(n) => n.as_i64().unwrap_or_else(|| n.as_f64().unwrap_or(0.0) as i64),
        _ => 0,
    }
}

// ISO 4217 minor-unit digits (parity with the Electron format.js helper).
pub fn currency_digits(cur: &str) -> u32 {
    match cur {
        "JPY" | "KRW" | "CLP" | "ISK" | "VND" | "UGX" => 0,
        "BHD" | "KWD" | "OMR" | "TND" | "LYD" | "IQD" | "JOD" => 3,
        _ => 2,
    }
}
