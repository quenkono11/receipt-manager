use crate::domain::receipt::Receipt;
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

pub const KEY_RE: &str = r"^[0-9a-f]{8}$";

pub fn is_key(s: &str) -> bool {
    s.len() == 8 && s.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

pub fn format_id(year: &str, n: usize) -> String {
    format!("REC-{}-{:05}", year, n)
}

pub fn file_name_for(id: &str, key: &str) -> String {
    format!("{}_{}.json", id, key)
}

pub fn new_key(taken: &HashSet<String>) -> Result<String, String> {
    let mut rng = rand::thread_rng();
    for _ in 0..1000 {
        let mut bytes = [0u8; 4];
        rng.fill_bytes(&mut bytes);
        let k = hex::encode(bytes);
        if !taken.contains(&k) {
            return Ok(k);
        }
    }
    Err("No free receipt key".to_string())
}

pub fn derive_key(created_at: Option<&str>, id: &str, purchased_at: &str) -> String {
    let input = format!("{}|{}|{}", created_at.unwrap_or(""), id, purchased_at);
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let res = hex::encode(hasher.finalize());
    res[..8].to_string()
}

#[derive(Debug, Clone)]
pub struct Planned {
    pub id: String,
    pub file: String,
}

pub fn plan_numbers(receipts: &[Receipt]) -> Result<HashMap<String, Planned>, String> {
    let mut by_year: HashMap<String, Vec<&Receipt>> = HashMap::new();
    for r in receipts {
        let y = r.purchased_at.get(0..4).unwrap_or("0000").to_string();
        by_year.entry(y).or_default().push(r);
    }
    let mut plan = HashMap::new();
    for (year, mut list) in by_year {
        if list.len() > 99999 {
            return Err(format!("More than 99999 receipts in {}", year));
        }
        list.sort_by(|a, b| {
            a.purchased_at
                .cmp(&b.purchased_at)
                .then_with(|| a.created_at.as_deref().unwrap_or("").cmp(b.created_at.as_deref().unwrap_or("")))
                .then_with(|| a.key.cmp(&b.key))
        });
        for (idx, r) in list.into_iter().enumerate() {
            let id = format_id(&year, idx + 1);
            let file = file_name_for(&id, &r.key);
            plan.insert(r.key.clone(), Planned { id, file });
        }
    }
    Ok(plan)
}
