// Port of lib/update.js: version parsing/comparison and repository extraction.
// The network check itself is wired in the commands layer; these are pure and testable.
use crate::state::UpdateInfo;
use serde_json::Value;

const VERSION_PARTS: usize = 3;

// "v1.2.0" or "1.2.0" -> Some((1,2,0)); anything else (e.g. "1.2.0-beta") -> None.
pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let t = s.trim();
    let t = t.strip_prefix('v').unwrap_or(t);
    let parts: Vec<&str> = t.split('.').collect();
    if parts.len() != VERSION_PARTS {
        return None;
    }
    let mut out = [0u64; 3];
    for (i, p) in parts.iter().enumerate() {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        out[i] = p.parse::<u64>().ok()?;
    }
    Some((out[0], out[1], out[2]))
}

// True only when `remote` is a higher version than `local`.
pub fn is_newer(remote: &str, local: &str) -> bool {
    let (a, b) = match (parse_version(remote), parse_version(local)) {
        (Some(a), Some(b)) => ([a.0, a.1, a.2], [b.0, b.1, b.2]),
        _ => return false,
    };
    for i in 0..3 {
        if a[i] != b[i] {
            return a[i] > b[i];
        }
    }
    false
}

// Reads "owner/repo" from a repository field value (string or { url } object).
pub fn repo_from_repository(repo: &Value) -> Option<String> {
    let r = match repo {
        Value::String(s) => s.clone(),
        Value::Object(_) => repo.get("url").and_then(|v| v.as_str())?.to_string(),
        _ => return None,
    };
    let mut r = r.trim().to_string();
    if let Some(stripped) = r.strip_prefix("git+") {
        r = stripped.to_string();
    }
    if let Some(stripped) = r.strip_suffix(".git") {
        r = stripped.to_string();
    }
    while r.ends_with('/') {
        r.pop();
    }

    // Strip a leading scheme/owner prefix to isolate owner/repo.
    let candidate = strip_repo_prefix(&r)?;
    if valid_repo(&candidate) {
        Some(candidate)
    } else {
        None
    }
}

fn strip_repo_prefix(r: &str) -> Option<String> {
    let prefixes = [
        "github:",
        "https://github.com/",
        "http://github.com/",
        "https://www.github.com/",
        "git@github.com:",
        "ssh://git@github.com/",
        "git://github.com/",
    ];
    for p in prefixes {
        if let Some(rest) = r.strip_prefix(p) {
            return Some(rest.to_string());
        }
    }
    Some(r.to_string())
}

fn valid_repo(s: &str) -> bool {
    // ^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$ and exactly one slash
    let parts: Vec<&str> = s.split('/').collect();
    if parts.len() != 2 {
        return false;
    }
    parts.iter().all(|p| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || b == b'-')
    })
}

// Port of checkForUpdate(): asks the GitHub API for the latest release and returns
// { version, url } only when a newer, non-draft, non-prerelease version exists.
// Every failure (offline, rate limit, bad answer) resolves to None.
pub async fn check_for_update(http: &reqwest::Client, repo: &str, current: &str) -> Option<UpdateInfo> {
    if repo.is_empty() || !valid_repo(repo) {
        return None;
    }
    let url = format!("https://api.github.com/repos/{}/releases/latest", repo);
    let res = http
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "receipt-manager")
        .send()
        .await
        .ok()?;
    if !res.status().is_success() {
        return None;
    }
    let rel: Value = res.json().await.ok()?;
    if rel.get("draft").and_then(|v| v.as_bool()).unwrap_or(false) {
        return None;
    }
    if rel.get("prerelease").and_then(|v| v.as_bool()).unwrap_or(false) {
        return None;
    }
    let tag = rel.get("tag_name").and_then(|v| v.as_str()).unwrap_or("");
    if !is_newer(tag, current) {
        return None;
    }
    let (maj, min, pat) = parse_version(tag)?;
    let version = format!("{}.{}.{}", maj, min, pat);
    let url = rel
        .get("html_url")
        .and_then(|v| v.as_str())
        .filter(|u| u.starts_with("https://github.com/"))
        .map(|u| u.to_string())
        .unwrap_or_else(|| format!("https://github.com/{}/releases/latest", repo));
    Some(UpdateInfo { version, url })
}