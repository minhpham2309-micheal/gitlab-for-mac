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

/// Supported GitLab source code archive formats in the exact order shown on
/// GitLab's Tags download dropdown (`Download source code`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveFormat {
    Zip,
    TarGz,
    TarBz2,
    Tar,
}

impl ArchiveFormat {
    pub const ALL: [Self; 4] = [Self::Zip, Self::TarGz, Self::TarBz2, Self::Tar];

    pub const fn ext(self) -> &'static str {
        match self {
            Self::Zip => "zip",
            Self::TarGz => "tar.gz",
            Self::TarBz2 => "tar.bz2",
            Self::Tar => "tar",
        }
    }

    pub const fn label(self) -> &'static str {
        self.ext()
    }
}

fn sanitize_archive_segment(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '-'
            } else {
                c
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches(|c| c == '.' || c == '-' || c == ' ');
    if trimmed.is_empty() { fallback.into() } else { trimmed.into() }
}

/// Builds GitLab's `<project>-<tag>.<ext>` archive filename safely for local disk writes.
pub fn tag_archive_filename(project_slug: &str, tag_name: &str, format: ArchiveFormat) -> String {
    let base = project_slug.rsplit('/').next().unwrap_or(project_slug);
    let proj = sanitize_archive_segment(base, "repository");
    let tag = sanitize_archive_segment(tag_name, "tag");
    format!("{proj}-{tag}.{}", format.ext())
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

    #[test]
    fn formats_and_sanitizes_tag_archive_filenames() {
        assert_eq!(ArchiveFormat::ALL.map(ArchiveFormat::ext), ["zip", "tar.gz", "tar.bz2", "tar"]);
        assert_eq!(tag_archive_filename("acme/backend/demo-api", "v1.135.0", ArchiveFormat::Zip), "demo-api-v1.135.0.zip");
        assert_eq!(tag_archive_filename("demo-api", "release/2026.12", ArchiveFormat::TarGz), "demo-api-release-2026.12.tar.gz");
        assert_eq!(tag_archive_filename("demo-api", "v2.0", ArchiveFormat::TarBz2), "demo-api-v2.0.tar.bz2");
        assert_eq!(tag_archive_filename("demo-api", "v2.0", ArchiveFormat::Tar), "demo-api-v2.0.tar");
        assert_eq!(tag_archive_filename("..", "../../../etc/passwd", ArchiveFormat::Zip), "repository-etc-passwd.zip");
        assert!(!tag_archive_filename("repo", "../evil", ArchiveFormat::Zip).contains('/'));
        assert!(!tag_archive_filename("repo", r"a\b:c", ArchiveFormat::Zip).contains('\\'));
    }
}
