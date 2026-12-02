use url::{Origin, Url};

use crate::config::{is_loopback_host, HostAuth};
use crate::gitlab::client::GitLab;
use crate::gitlab::error::{GitLabError, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CableEndpoint {
    pub cable_url: Url,
    pub origin_header: String,
    pub is_loopback: bool,
}

fn is_dot_segment(seg: &str) -> bool {
    let lower = seg.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "." | ".." | "%2e" | "%2e%2e" | ".%2e" | "%2e."
    )
}

fn validate_raw_api_host(raw_host: &str) -> Result<()> {
    let trimmed = raw_host.trim();
    if trimmed.is_empty() {
        return Err(GitLabError::Message("empty api_host".into()));
    }
    if trimmed.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace()) {
        return Err(GitLabError::Message(
            "api_host contains disallowed control or whitespace characters".into(),
        ));
    }
    if trimmed.contains(['?', '#', '@', '\\']) {
        return Err(GitLabError::Message(
            "api_host contains disallowed query, fragment, credential, or backslash characters"
                .into(),
        ));
    }
    if let Some((_, path_part)) = trimmed.split_once('/') {
        for seg in path_part.split('/') {
            if is_dot_segment(seg) {
                return Err(GitLabError::Message(
                    "api_host contains disallowed relative path segment".into(),
                ));
            }
        }
    }
    Ok(())
}

pub fn build_cable_endpoint(client: &GitLab) -> Result<CableEndpoint> {
    build_cable_endpoint_from_auth(client.auth(), client.origin())
}

pub fn build_cable_endpoint_from_auth(
    auth: &HostAuth,
    expected_origin: &Origin,
) -> Result<CableEndpoint> {
    validate_raw_api_host(&auth.api_host)?;
    let api_url = auth
        .api_base_url()
        .map_err(|err| GitLabError::Message(err.to_string()))?;
    if api_url.query().is_some() || api_url.fragment().is_some() {
        return Err(GitLabError::Message(
            "api_base_url must not contain query or fragment".into(),
        ));
    }
    if !api_url.username().is_empty() || api_url.password().is_some() {
        return Err(GitLabError::Message(
            "api_base_url must not contain embedded credentials".into(),
        ));
    }
    if api_url.origin() != *expected_origin {
        return Err(GitLabError::Message(
            "api_base_url origin does not match authenticated origin".into(),
        ));
    }

    let is_loopback = is_loopback_host(&api_url);
    let ws_scheme = match api_url.scheme() {
        "https" => "wss",
        "http" if is_loopback => "ws",
        other => {
            return Err(GitLabError::Message(format!(
                "refusing insecure WebSocket scheme for '{other}' on non-loopback host"
            )));
        }
    };

    let origin_header = expected_origin.ascii_serialization();
    if origin_header == "null" {
        return Err(GitLabError::Message("opaque origin is not allowed".into()));
    }

    let mut segments: Vec<String> = api_url
        .path_segments()
        .map(|iter| {
            iter.filter(|seg| !seg.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    if segments.iter().any(|s| s == "." || s == "..") {
        return Err(GitLabError::Message(
            "relative path segment in api_base_url is not allowed".into(),
        ));
    }
    if segments.len() >= 2
        && segments[segments.len() - 2] == "api"
        && segments[segments.len() - 1] == "v4"
    {
        segments.truncate(segments.len() - 2);
    }
    segments.push("-".into());
    segments.push("cable".into());

    let mut cable_url = api_url.clone();
    cable_url
        .set_scheme(ws_scheme)
        .map_err(|_| GitLabError::Message("failed to map WebSocket scheme".into()))?;
    cable_url.set_query(None);
    cable_url.set_fragment(None);
    {
        let mut path_mut = cable_url
            .path_segments_mut()
            .map_err(|_| GitLabError::Message("cannot build cable path".into()))?;
        path_mut.clear();
        path_mut.extend(segments.iter().map(String::as_str));
    }

    Ok(CableEndpoint {
        cable_url,
        origin_header,
        is_loopback,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_auth(proto: &str, api_host: &str) -> HostAuth {
        HostAuth {
            hostname: "gitlab.example.com".into(),
            api_host: api_host.into(),
            api_protocol: proto.into(),
            token: "test-bearer-fixture-01".into(),
            user: None,
        }
    }

    #[test]
    fn builds_wss_with_and_without_subpath_and_loopback_ws() {
        let auth = mk_auth("https", "gitlab.example.com/sub");
        let origin = auth.origin().unwrap();
        let ep = build_cable_endpoint_from_auth(&auth, &origin).unwrap();
        assert_eq!(ep.cable_url.as_str(), "wss://gitlab.example.com/sub/-/cable");
        assert_eq!(ep.origin_header, "https://gitlab.example.com");
        assert!(!ep.is_loopback);

        let local = mk_auth("http", "127.0.0.1:8080");
        let local_origin = local.origin().unwrap();
        let local_ep = build_cable_endpoint_from_auth(&local, &local_origin).unwrap();
        assert_eq!(local_ep.cable_url.as_str(), "ws://127.0.0.1:8080/-/cable");
        assert_eq!(local_ep.origin_header, "http://127.0.0.1:8080");
        assert!(local_ep.is_loopback);
    }

    #[test]
    fn rejects_non_loopback_http_query_fragment_credentials_and_dotdot() {
        let dummy_origin = Url::parse("https://gitlab.example.com").unwrap().origin();
        for (proto, host) in [
            ("http", "gitlab.example.com"),
            ("https", "gitlab.example.com?evil=1"),
            ("https", "gitlab.example.com#frag"),
            ("https", "user:pass@gitlab.example.com"),
            ("https", "gitlab.example.com/a/../b"),
            ("https", "gitlab.example.com/a/%2e%2e/b"),
            ("https", "gitlab.example.com/a/.\t./b"),
        ] {
            let auth = mk_auth(proto, host);
            let origin = auth.origin().unwrap_or_else(|_| dummy_origin.clone());
            assert!(
                build_cable_endpoint_from_auth(&auth, &origin).is_err(),
                "expected rejection for {proto}://{host}"
            );
        }
    }
}
