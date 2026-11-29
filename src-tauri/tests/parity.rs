// Differential parity tests: Rust domain must match the Electron fixture outputs
// generated from lib/receipts.js and lib/update.js (test/fixtures/expected/domain.json).
use receipt_manager_lib::domain::numbering;
use receipt_manager_lib::domain::receipt;
use receipt_manager_lib::domain::report;
use receipt_manager_lib::updates;
use serde_json::Value;
use std::collections::HashMap;
use std::fs;

fn fixtures() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../test/fixtures/expected/domain.json");
    let text = fs::read_to_string(path).expect("fixtures file missing; run the fixture generator");
    serde_json::from_str(&text).expect("fixtures are not valid JSON")
}

// Normalize numbers to f64 (rounded to 6 dp) so 7 vs 7.0 compare equal, recursively.
fn norm(v: &Value) -> Value {
    match v {
        Value::Number(n) => {
            let f = n.as_f64().unwrap_or(0.0);
            let r = (f * 1_000_000.0).round() / 1_000_000.0;
            Value::from(r)
        }
        Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
        Value::Object(o) => {
            let mut m = serde_json::Map::new();
            for (k, val) in o {
                m.insert(k.clone(), norm(val));
            }
            Value::Object(m)
        }
        other => other.clone(),
    }
}

fn assert_eq_json(label: &str, actual: &Value, expected: &Value) {
    let a = norm(actual);
    let e = norm(expected);
    assert_eq!(a, e, "mismatch for {label}\n actual:   {a}\n expected: {e}");
}

#[test]
fn totals_match_fixtures() {
    let fx = fixtures();
    for (i, case) in fx["totals"].as_array().unwrap().iter().enumerate() {
        let input = &case["input"];
        let expected = &case["output"];
        let totals = receipt::receipt_totals_json(input);
        let actual = serde_json::to_value(&totals).unwrap();
        assert_eq_json(&format!("totals[{i}]"), &actual, expected);
    }
}

#[test]
fn item_lines_match_fixtures() {
    let fx = fixtures();
    for (i, case) in fx["itemLines"].as_array().unwrap().iter().enumerate() {
        let input = &case["input"];
        let expected = &case["output"];
        let actual = Value::Object(receipt::item_line_json(input));
        assert_eq_json(&format!("itemLines[{i}]"), &actual, expected);
    }
}

#[test]
fn validation_matches_fixtures() {
    let fx = fixtures();
    for (i, case) in fx["validation"].as_array().unwrap().iter().enumerate() {
        let input = &case["input"];
        let expected = &case["output"];
        let actual = receipt::validate_receipt(input);
        let actual = match actual {
            Some(s) => Value::String(s),
            None => Value::Null,
        };
        assert_eq_json(&format!("validation[{i}]"), &actual, expected);
    }
}

#[test]
fn sanitize_matches_fixtures() {
    let fx = fixtures();
    let prev = serde_json::json!({"createdAt":"2026-01-01T00:00:00.000Z","updatedAt":"2026-01-02T00:00:00.000Z"});
    let actual = receipt::sanitize_receipt(&fx["sanitizeInput"], "REC-2026-00001", "a1b2c3d4", Some(&prev), false);
    assert_eq_json("sanitize", &actual, &fx["sanitize"]);
}

#[test]
fn migrate_v1_matches_fixtures() {
    let fx = fixtures();
    let (receipt_v, migrated) = receipt::migrate(&fx["migrateV1Input"]);
    assert!(migrated);
    assert_eq_json("migrateV1", &receipt_v, &fx["migrateV1"]);

    let (receipt_b, migrated_b) = receipt::migrate(&fx["migrateV1BInput"]);
    assert!(migrated_b);
    assert_eq_json("migrateV1B", &receipt_b, &fx["migrateV1B"]);
}

#[test]
fn derive_key_matches_fixtures() {
    let fx = fixtures();
    let v1 = &fx["migrateV1Input"];
    let key = numbering::derive_key(
        v1.get("createdAt").and_then(|v| v.as_str()),
        v1.get("id").and_then(|v| v.as_str()).unwrap_or(""),
        v1.get("purchasedAt").and_then(|v| v.as_str()).unwrap_or(""),
    );
    assert_eq!(key, fx["deriveKeyV1"].as_str().unwrap());
}

#[test]
fn plan_numbers_match_fixtures() {
    let fx = fixtures();
    let input = fx["planNumbers"]["input"].as_array().unwrap();
    let receipts: Vec<receipt::Receipt> = input
        .iter()
        .map(|v| serde_json::from_value(v.clone()).unwrap())
        .collect();
    let plan = numbering::plan_numbers(&receipts).expect("plan");
    let expected = fx["planNumbers"]["output"].as_object().unwrap();
    assert_eq!(plan.len(), expected.len());
    for (key, exp) in expected {
        let p = plan.get(key).unwrap_or_else(|| panic!("missing plan for {key}"));
        assert_eq!(p.id, exp["id"].as_str().unwrap(), "id for {key}");
        assert_eq!(p.file, exp["file"].as_str().unwrap(), "file for {key}");
    }
}

#[test]
fn file_name_and_id_match_fixtures() {
    let fx = fixtures();
    let f = &fx["fileNameFor"];
    let got = numbering::file_name_for(
        f["input"]["id"].as_str().unwrap(),
        f["input"]["key"].as_str().unwrap(),
    );
    assert_eq!(got, f["output"].as_str().unwrap());

    for (i, case) in fx["formatId"].as_array().unwrap().iter().enumerate() {
        let y = case["input"]["y"].as_u64().unwrap().to_string();
        let n = case["input"]["n"].as_u64().unwrap() as usize;
        let got = numbering::format_id(&y, n);
        assert_eq!(got, case["output"].as_str().unwrap(), "formatId[{i}]");
    }
}

#[test]
fn update_parse_version_matches_fixtures() {
    let fx = fixtures();
    for case in fx["update"]["parseVersion"].as_array().unwrap() {
        let s = case["s"].as_str().unwrap();
        let got = updates::parse_version(s);
        let got = match got {
            Some((a, b, c)) => serde_json::json!([a, b, c]),
            None => Value::Null,
        };
        assert_eq_json(&format!("parseVersion({s:?})"), &got, &case["out"]);
    }
}

#[test]
fn update_is_newer_matches_fixtures() {
    let fx = fixtures();
    for case in fx["update"]["isNewer"].as_array().unwrap() {
        let r = case["r"].as_str().unwrap();
        let l = case["l"].as_str().unwrap();
        let got = updates::is_newer(r, l);
        assert_eq!(got, case["out"].as_bool().unwrap(), "isNewer({r},{l})");
    }
}

#[test]
fn update_repo_matches_fixtures() {
    let fx = fixtures();
    for (i, case) in fx["update"]["repoFromPackage"].as_array().unwrap().iter().enumerate() {
        let repo = &case["in"];
        let got = updates::repo_from_repository(repo);
        let got = match got {
            Some(s) => Value::String(s),
            None => Value::Null,
        };
        assert_eq_json(&format!("repoFromPackage[{i}]"), &got, &case["out"]);
    }
}

// Silence unused warnings for helpers referenced only in some cfgs.
#[allow(dead_code)]
fn _unused(_: HashMap<String, Value>) {}

fn report_fixtures() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../test/fixtures/expected/reports.json");
    let text = fs::read_to_string(path).expect("reports fixtures missing; run the report fixture generator");
    serde_json::from_str(&text).expect("reports fixtures are not valid JSON")
}

#[test]
fn build_report_matches_fixtures() {
    let fx = report_fixtures();
    for (i, case) in fx["reports"].as_array().unwrap().iter().enumerate() {
        let period = case["period"].as_str().unwrap();
        let anchor = case["anchor"].as_str().unwrap();
        let currency = case["currency"].as_str().unwrap();
        let list = case["receipts"].as_array().unwrap();
        let actual = report::build_report(list, period, anchor, currency);
        assert_eq_json(&format!("report[{i}] {period} {anchor} {currency}"), &actual, &case["output"]);
    }
}

#[test]
fn receipts_to_csv_matches_fixtures() {
    let fx = report_fixtures();
    let csv = &fx["csv"];
    let receipt = &csv["receipt"];
    let receipts = vec![receipt.clone()];
    let en = report::receipts_to_csv(
        &receipts,
        "EUR",
        2,
        "en",
        &csv["headersEn"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect::<Vec<_>>(),
    );
    assert_eq!(en, csv["en"].as_str().unwrap(), "CSV en");

    let de = report::receipts_to_csv(
        &receipts,
        "EUR",
        2,
        "de",
        &csv["headersDe"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect::<Vec<_>>(),
    );
    assert_eq!(de, csv["de"].as_str().unwrap(), "CSV de");
}