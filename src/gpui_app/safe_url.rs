use url::{Origin, Url};

use crate::text_util::scrub_tokens;

pub fn validate_open_url(raw: &str) -> Result<Url, String> {
    let trimmed = raw.trim();
    let url = Url::parse(trimmed).map_err(|err| format!("Invalid URL: {err}"))?;
    match url.scheme() {
        "http" | "https" => {}
        scheme => {
            return Err(format!("Blocked opening non-HTTP(S) URL scheme '{scheme}'"));
        }
    }
    if url.host_str().is_none() {
        return Err("Blocked URL without host".into());
    }
    Ok(url)
}

pub fn validate_origin_url(raw: &str, expected_origin: &Origin) -> Result<Url, String> {
    let url = validate_open_url(raw)?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Blocked URL containing embedded credentials".into());
    }
    if url.origin() != *expected_origin {
        return Err("Blocked URL outside the active GitLab host origin".into());
    }
    Ok(url)
}

pub fn safe_open_url(raw: &str) -> Result<String, String> {
    let url = validate_open_url(raw)?;
    open::that(url.as_str()).map_err(|err| format!("Failed to open browser: {err}"))?;
    Ok(format!("Opened {}", scrub_tokens(url.as_str(), None)))
}

pub fn safe_open_gitlab_url(
    raw: &str,
    expected_origin: &Origin,
    active_token: Option<&str>,
) -> Result<String, String> {
    let url = validate_origin_url(raw, expected_origin)?;
    open::that(url.as_str()).map_err(|err| format!("Failed to open browser: {err}"))?;
    Ok(format!("Opened {}", scrub_tokens(url.as_str(), active_token)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_http_and_https_urls() {
        assert!(validate_open_url("https://gitlab.com/group/project").is_ok());
        assert!(validate_open_url("http://localhost:8080/group/project").is_ok());
    }

    #[test]
    fn rejects_dangerous_schemes_and_relative_urls() {
        for bad in [
            "file:///etc/passwd",
            "smb://evil.local/share",
            "javascript:alert(1)",
            "vscode://file/Users/example",
            "data:text/html,<script>alert(1)</script>",
            "/relative/path",
            "mailto:user@example.com",
        ] {
            assert!(validate_open_url(bad).is_err(), "should reject {bad}");
        }
    }

    #[test]
    fn validate_origin_url_enforces_origin_parity_and_rejects_userinfo() {
        let origin = Url::parse("https://gitlab.example.com/api/v4").unwrap().origin();
        assert!(validate_origin_url("https://gitlab.example.com/acme/app.atom", &origin).is_ok());
        assert!(validate_origin_url("https://evil.example.com/acme/app.atom", &origin).is_err());
        assert!(validate_origin_url("http://gitlab.example.com/acme/app.atom", &origin).is_err());
        assert!(validate_origin_url("https://user:pass@gitlab.example.com/acme/app.atom", &origin).is_err());
    }
}
