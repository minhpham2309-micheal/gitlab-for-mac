use thiserror::Error;

use crate::text_util::scrub_tokens;

#[derive(Debug, Error, Clone)]
pub enum GitLabError {
    #[error("{0}")]
    Message(String),
    #[error("HTTP {status}: {body}")]
    Http { status: u16, body: String },
}

impl From<reqwest::Error> for GitLabError {
    fn from(err: reqwest::Error) -> Self {
        GitLabError::Message(scrub_tokens(&err.without_url().to_string(), None))
    }
}

impl GitLabError {
    pub fn from_status(status: reqwest::StatusCode, body: String) -> Self {
        Self::from_status_redacted(status, body, None)
    }

    pub fn from_status_redacted(
        status: reqwest::StatusCode,
        body: String,
        active_token: Option<&str>,
    ) -> Self {
        let cleaned = scrub_tokens(&body, active_token);
        let snippet: String = cleaned.chars().take(240).collect();
        GitLabError::Http {
            status: status.as_u16(),
            body: snippet,
        }
    }
}

pub type Result<T> = std::result::Result<T, GitLabError>;
