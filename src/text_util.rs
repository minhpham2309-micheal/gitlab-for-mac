const GITLAB_TOKEN_PREFIXES: &[&str] = &["glpat-", "gldt-", "glrt-", "glcbt-", "glsoat-"];

pub fn ellipsis(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_string();
    }
    let tail: String = text.chars().rev().take(max.saturating_sub(1)).collect();
    format!("…{}", tail.chars().rev().collect::<String>())
}

fn is_token_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'+' | b'/' | b'=' | b'~')
}

fn scrub_labeled_header(input: &str, label: &[u8], sep_colon: bool) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        let label_end = i + label.len();
        if label_end < bytes.len()
            && bytes[i..label_end].eq_ignore_ascii_case(label)
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric())
        {
            let mut j = label_end;
            let sep_ok = if sep_colon {
                if bytes[j] == b':' {
                    j += 1;
                    true
                } else {
                    false
                }
            } else {
                matches!(bytes[j], b' ' | b'\t')
            };
            if sep_ok {
                while j < bytes.len() && matches!(bytes[j], b' ' | b'\t') {
                    j += 1;
                }
                let start = j;
                while j < bytes.len() && is_token_char(bytes[j]) {
                    j += 1;
                }
                if j > start {
                    out.push_str(&input[i..start]);
                    out.push_str("[REDACTED]");
                    i = j;
                    continue;
                }
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn scrub_prefixed_tokens(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < bytes.len() {
        if let Some(prefix) = GITLAB_TOKEN_PREFIXES
            .iter()
            .find(|p| input[i..].starts_with(**p))
        {
            let mut end = i + prefix.len();
            while end < bytes.len() && is_token_char(bytes[end]) {
                end += 1;
            }
            if end > i + prefix.len() {
                out.push_str("[REDACTED]");
                i = end;
                continue;
            }
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

pub fn scrub_tokens(text: &str, active_token: Option<&str>) -> String {
    let mut out = match active_token {
        Some(tok) if !tok.is_empty() => text.replace(tok, "[REDACTED]"),
        _ => text.to_string(),
    };
    out = scrub_labeled_header(&out, b"bearer", false);
    out = scrub_labeled_header(&out, b"private-token", true);
    scrub_prefixed_tokens(&out)
}

#[cfg(test)]
mod tests {
    use super::{ellipsis, scrub_tokens};

    #[test]
    fn ellipsis_keeps_short_text() {
        assert_eq!(ellipsis("abc", 8), "abc");
    }

    #[test]
    fn ellipsis_keeps_path_tail() {
        assert_eq!(ellipsis("group/very/long/project", 10), "…g/project");
    }

    #[test]
    fn scrub_tokens_redacts_active_bearer_and_prefixes() {
        let pat = ["gl", "pat-", "aaaaaaaaaa"].concat();
        let rt = ["gl", "rt-", "bbbbbbbbbb"].concat();
        let bearer_val = "aaaaaaaaaa";
        let priv_val = "bbbbbbbbbb";
        let active_val = "cccccccccc";
        let msg = format!(
            "Authorization: Bearer {bearer_val} PRIVATE-TOKEN: {priv_val} {pat} {rt} {active_val}"
        );
        let scrubbed = scrub_tokens(&msg, Some(active_val));
        assert!(!scrubbed.contains(bearer_val));
        assert!(!scrubbed.contains(priv_val));
        assert!(!scrubbed.contains(&pat));
        assert!(!scrubbed.contains(&rt));
        assert!(!scrubbed.contains(active_val));
        assert!(scrubbed.contains("Bearer [REDACTED]"));
        assert!(scrubbed.contains("PRIVATE-TOKEN: [REDACTED]"));
    }
}
