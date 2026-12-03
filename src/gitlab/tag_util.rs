/// Client-side tag name validation matching GitLab's `Tags::CreateService` and
/// `git-check-ref-format` rules.
pub fn validate_tag_name(raw: &str) -> Result<&str, &'static str> {
    if raw.trim().is_empty() {
        return Err("Tag name is required.");
    }
    if raw.chars().any(char::is_whitespace) {
        return Err("Tag name invalid. Tag names cannot have spaces in them.");
    }
    if !is_valid_git_ref_name(raw) {
        return Err("Tag name invalid");
    }
    Ok(raw)
}

fn is_valid_git_ref_name(name: &str) -> bool {
    if name == "@"
        || name.starts_with('/')
        || name.ends_with('/')
        || name.ends_with('.')
        || name.contains("//")
        || name.contains("..")
        || name.contains("@{")
    {
        return false;
    }
    if name.bytes().any(|b| b < 0x20 || b == 0x7f || matches!(b, b'~' | b'^' | b':' | b'?' | b'*' | b'[' | b'\\')) {
        return false;
    }
    for component in name.split('/') {
        if component.is_empty() || component.starts_with('.') || component.ends_with(".lock") {
            return false;
        }
    }
    true
}

/// Returns `true` when `query` looks like a Git commit SHA (7..=40 ASCII hex characters).
pub fn is_commit_sha_query(query: &str) -> bool {
    let q = query.trim();
    (7..=40).contains(&q.len()) && q.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_good_and_bad_tag_names() {
        assert_eq!(validate_tag_name("v1.0.0"), Ok("v1.0.0"));
        assert_eq!(validate_tag_name("release/2026.12-rc1"), Ok("release/2026.12-rc1"));
        assert_eq!(validate_tag_name("v1.0.0+build.42"), Ok("v1.0.0+build.42"));

        assert_eq!(validate_tag_name(""), Err("Tag name is required."));
        assert_eq!(validate_tag_name("   "), Err("Tag name is required."));
        assert_eq!(
            validate_tag_name("v1.0 0"),
            Err("Tag name invalid. Tag names cannot have spaces in them.")
        );
        assert_eq!(
            validate_tag_name(" v1.0.0"),
            Err("Tag name invalid. Tag names cannot have spaces in them.")
        );
        for bad in [
            "v1..2",
            "v1~2",
            "v1^2",
            "v1:2",
            "v1?2",
            "v1*2",
            "v1[0]",
            r"v1\2",
            "/v1.0",
            "v1.0/",
            "v1//0",
            ".hidden",
            "dir/.hidden",
            "v1.0.",
            "v1.lock",
            "release/v1.lock",
            "v1@{0}",
            "@",
        ] {
            assert_eq!(validate_tag_name(bad), Err("Tag name invalid"), "expected invalid: {bad}");
        }
    }

    #[test]
    fn detects_commit_sha_queries() {
        assert!(is_commit_sha_query("8be0fca"));
        assert!(is_commit_sha_query("8be0fca1"));
        assert!(is_commit_sha_query("2695effb5807a22ff3d138d593fd856244e155e7"));
        assert!(!is_commit_sha_query("8be0fc"));
        assert!(!is_commit_sha_query("main"));
        assert!(!is_commit_sha_query("v1.0.0"));
        assert!(!is_commit_sha_query("8be0fca1g"));
    }
}
