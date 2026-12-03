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

    /// Extracts a human-readable error message from GitLab JSON error responses
    /// (`{"message":"..."}`, `{"message":["..."]}`, `{"error":"..."}`) for inline UI alerts.
    pub fn api_message(&self) -> String {
        match self {
            GitLabError::Message(msg) => msg.clone(),
            GitLabError::Http { status, body } => {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
                    if let Some(msg) = val.get("message").and_then(extract_json_message) {
                        return msg;
                    }
                    if let Some(err) = val.get("error").and_then(extract_json_message) {
                        return err;
                    }
                }
                let trimmed = body.trim();
                if *status == 429 && trimmed.is_empty() {
                    return "Too many tag creation requests. Please try again later.".into();
                }
                if trimmed.is_empty() {
                    format!("Request failed with HTTP {status}")
                } else {
                    format!("HTTP {status}: {trimmed}")
                }
            }
        }
    }
}

fn extract_json_message(val: &serde_json::Value) -> Option<String> {
    if let Some(s) = val.as_str() {
        let trimmed = s.trim();
        return (!trimmed.is_empty()).then(|| trimmed.to_string());
    }
    if let Some(arr) = val.as_array() {
        let parts: Vec<&str> = arr
            .iter()
            .filter_map(|v| v.as_str().map(str::trim).filter(|s| !s.is_empty()))
            .collect();
        if !parts.is_empty() {
            return Some(parts.join(", "));
        }
    }
    None
}

pub type Result<T> = std::result::Result<T, GitLabError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_message_extracts_gitlab_json_message_and_fallbacks() {
        let dup = GitLabError::Http {
            status: 400,
            body: r#"{"message":"Tag v1.0.0 already exists"}"#.into(),
        };
        assert_eq!(dup.api_message(), "Tag v1.0.0 already exists");

        let arr = GitLabError::Http {
            status: 400,
            body: r#"{"message":["Tag name invalid","Target is empty"]}"#.into(),
        };
        assert_eq!(arr.api_message(), "Tag name invalid, Target is empty");

        let err = GitLabError::Http {
            status: 403,
            body: r#"{"error":"insufficient_scope"}"#.into(),
        };
        assert_eq!(err.api_message(), "insufficient_scope");

        let rl = GitLabError::Http { status: 429, body: String::new() };
        assert!(rl.api_message().contains("Too many"));
    }
}
