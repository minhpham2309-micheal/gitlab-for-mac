use semver::Version;
use url::Url;

pub fn parse_canary_base_version(body: Option<&str>, name: Option<&str>) -> Option<String> {
    if let Some(body) = body
        && let Some(start) = body.find("-canary.")
    {
        let base: String = body[..start]
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect::<String>()
            .chars()
            .rev()
            .collect();
        if Version::parse(&base).is_ok() {
            return Some(base);
        }
    }
    if let Some(name) = name {
        for raw in name.split_whitespace() {
            let token = raw.trim_matches(|c: char| matches!(c, '(' | ')' | '[' | ']' | ',' | ':'));
            if let Some(rest) = token.strip_prefix('v').or_else(|| token.strip_prefix('V'))
                && Version::parse(rest).is_ok()
            {
                return Some(rest.to_string());
            }
        }
    }
    None
}

pub fn is_allowed_download_url(raw: &str) -> bool {
    let Ok(url) = Url::parse(raw) else {
        return false;
    };
    match url.scheme() {
        "https" => true,
        "http" => matches!(
            url.host_str(),
            Some("127.0.0.1" | "localhost" | "::1" | "[::1]")
        ),
        _ => false,
    }
}

pub fn parse_sha256_manifest(manifest: &str, target_filename: &str) -> Option<String> {
    for raw_line in manifest.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.splitn(2, |c: char| c.is_ascii_whitespace());
        let hash = parts.next()?.trim();
        let rest = parts.next()?.trim();
        let trimmed = rest.strip_prefix('*').unwrap_or(rest);
        let file = trimmed.strip_prefix("./").unwrap_or(trimmed);
        if file == target_filename
            && hash.len() == 64
            && hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

pub fn clean_release_notes(raw: &str) -> String {
    let mut out = Vec::new();
    let mut in_checksums = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("### SHA-256 Checksums") {
            in_checksums = true;
            continue;
        }
        if in_checksums {
            if trimmed.starts_with("## ") || trimmed.starts_with("### ") {
                in_checksums = false;
            } else {
                continue;
            }
        }
        out.push(line);
    }
    let stripped: Vec<&str> = out
        .iter()
        .copied()
        .skip_while(|line| {
            let t = line.trim();
            t.is_empty()
                || t.starts_with("## Rolling Canary Build")
                || t.starts_with("Automated post-merge build from ")
        })
        .collect();
    let chosen = if stripped.is_empty() { &out[..] } else { &stripped[..] };
    chosen.join("\n").trim().to_string()
}

pub fn format_bytes(bytes: u64) -> String {
    const MIB: f64 = 1024.0 * 1024.0;
    const KIB: f64 = 1024.0;
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / MIB)
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / KIB)
    } else {
        format!("{bytes} B")
    }
}
