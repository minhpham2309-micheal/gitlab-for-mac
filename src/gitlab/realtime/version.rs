use std::time::Duration;

use reqwest::{redirect, Client};
use serde::Deserialize;
use url::Url;

use crate::config::is_loopback_host;
use crate::gitlab::client::GitLab;
use crate::gitlab::error::{GitLabError, Result};
use crate::gitlab::http_util::should_attach_token;

pub const MAX_VERSION_BODY_BYTES: usize = 16 * 1024;
const MAX_ERROR_BODY_BYTES: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerVersion {
    pub version: String,
    pub revision: String,
    pub major: Option<u64>,
    pub minor: Option<u64>,
}

impl ServerVersion {
    pub fn parse(version: String, revision: String) -> Self {
        let (major, minor) = parse_major_minor(&version);
        Self {
            version,
            revision,
            major,
            minor,
        }
    }

    pub fn supports_at_least(&self, req_major: u64, req_minor: u64) -> Option<bool> {
        let (maj, min) = (self.major?, self.minor?);
        Some((maj, min) >= (req_major, req_minor))
    }
}

fn parse_major_minor(raw: &str) -> (Option<u64>, Option<u64>) {
    let trimmed = raw.trim();
    if let Ok(ver) = semver::Version::parse(trimmed) {
        return (Some(ver.major), Some(ver.minor));
    }
    let core = trimmed.split(['-', '+']).next().unwrap_or("");
    let mut parts = core.split('.');
    let major = parts.next().and_then(|s| s.parse::<u64>().ok());
    let minor = parts.next().and_then(|s| s.parse::<u64>().ok());
    match (major, minor) {
        (Some(maj), Some(min)) => (Some(maj), Some(min)),
        _ => (None, None),
    }
}

#[derive(Deserialize)]
struct RawVersion {
    #[serde(default)]
    version: String,
    #[serde(default)]
    revision: String,
}

fn build_version_client(url: &Url) -> Result<Client> {
    let mut builder = Client::builder()
        .user_agent("gitlab-for-mac/0.2")
        .redirect(redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(10));
    if is_loopback_host(url) {
        builder = builder.no_proxy();
    }
    builder.build().map_err(GitLabError::from)
}

async fn read_capped_bytes(
    mut response: reqwest::Response,
    max_bytes: usize,
) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if bytes.len().saturating_add(chunk.len()) > max_bytes {
            return Err(GitLabError::Message(format!(
                "version response exceeds {max_bytes} byte safety limit"
            )));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

impl GitLab {
    pub async fn server_version(&self) -> Result<ServerVersion> {
        let url = self.url("/version")?;
        if !should_attach_token(&url, self.origin()) {
            return Err(GitLabError::Message(
                "refusing cross-origin /version probe".into(),
            ));
        }
        let client = build_version_client(&url)?;
        let response = client
            .get(url)
            .header("PRIVATE-TOKEN", &self.auth().token)
            .send()
            .await?;
        let status = response.status();
        if status.is_redirection() {
            return Err(GitLabError::Message(format!(
                "blocked redirect ({}) on /version probe",
                status.as_u16()
            )));
        }
        if !status.is_success() {
            let err_bytes = read_capped_bytes(response, MAX_ERROR_BODY_BYTES)
                .await
                .unwrap_or_default();
            return Err(GitLabError::from_status_redacted(
                status,
                String::from_utf8_lossy(&err_bytes).into_owned(),
                Some(&self.auth().token),
            ));
        }
        let bytes = read_capped_bytes(response, MAX_VERSION_BODY_BYTES).await?;
        let raw: RawVersion = serde_json::from_slice(&bytes)
            .map_err(|err| GitLabError::Message(err.to_string()))?;
        Ok(ServerVersion::parse(raw.version, raw.revision))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gitlab_ee_pre_and_unparseable_versions() {
        let ee = ServerVersion::parse("18.6.1-ee".into(), "abc123".into());
        assert_eq!((ee.major, ee.minor), (Some(18), Some(6)));
        assert_eq!(ee.supports_at_least(18, 6), Some(true));
        assert_eq!(ee.supports_at_least(18, 7), Some(false));

        let pre = ServerVersion::parse("17.10.0-pre".into(), "def456".into());
        assert_eq!((pre.major, pre.minor), (Some(17), Some(10)));

        let short = ServerVersion::parse("16.7".into(), "rev".into());
        assert_eq!((short.major, short.minor), (Some(16), Some(7)));

        let bad = ServerVersion::parse("unknown".into(), "".into());
        assert_eq!((bad.major, bad.minor), (None, None));
        assert_eq!(bad.supports_at_least(16, 7), None);
    }
}
