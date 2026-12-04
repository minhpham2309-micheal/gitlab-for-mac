//! HTTP error code -> Pajamas illustration resolver (`403..=503` + general fallback).
//!
//! Maps GitLab REST/GraphQL HTTP status codes and error messages to the official
//! Light/Dark pre-resolved `@gitlab/svgs` illustrations (`error/error-*-lg` and
//! `status/status-fail-md`) bundled offline in the binary.

use gpui_kit::{AnyElement, App, ElementId, SharedString};

use crate::gpui_app::pajamas::components::{GlEmptyState, GlEmptyStateMode};

/// All 8 official GitLab Pajamas HTTP error illustrations bundled in `@gitlab/svgs`.
pub const ALL_ERROR_ILLUSTRATIONS: &[&str] = &[
    "error/error-403-lg",
    "error/error-404-lg",
    "error/error-409-lg",
    "error/error-422-lg",
    "error/error-429-lg",
    "error/error-500-lg",
    "error/error-502-lg",
    "error/error-503-lg",
];

/// Map a numeric HTTP status code to its official Pajamas illustration path.
pub const fn error_illustration_for_status(status: u16) -> &'static str {
    match status {
        401 | 403 => "error/error-403-lg",
        404 => "error/error-404-lg",
        409 => "error/error-409-lg",
        422 => "error/error-422-lg",
        429 => "error/error-429-lg",
        500 => "error/error-500-lg",
        502 => "error/error-502-lg",
        503 | 504 => "error/error-503-lg",
        _ => "status/status-fail-md",
    }
}

/// Extract a known GitLab HTTP error status code from an API error string.
pub fn extract_http_status(msg: &str) -> Option<u16> {
    let lower = msg.to_ascii_lowercase();
    for code in [403_u16, 404, 409, 422, 429, 500, 502, 503, 504, 401] {
        let needle = code.to_string();
        if has_standalone_code(&lower, &needle) {
            return Some(code);
        }
    }
    if lower.contains("forbidden") || lower.contains("permission denied") || lower.contains("unauthorized") {
        Some(403)
    } else if lower.contains("not found") {
        Some(404)
    } else if lower.contains("conflict") {
        Some(409)
    } else if lower.contains("unprocessable") {
        Some(422)
    } else if lower.contains("too many requests") || lower.contains("rate limit") {
        Some(429)
    } else if lower.contains("bad gateway") {
        Some(502)
    } else if lower.contains("service unavailable") || lower.contains("gateway timeout") {
        Some(503)
    } else if lower.contains("internal server error") {
        Some(500)
    } else {
        None
    }
}

fn has_standalone_code(haystack: &str, code: &str) -> bool {
    let bytes = haystack.as_bytes();
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(code) {
        let abs = start + pos;
        let before_ok = abs == 0 || !bytes[abs - 1].is_ascii_digit();
        let end = abs + code.len();
        let after_ok = end == bytes.len() || !bytes[end].is_ascii_digit();
        if before_ok && after_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

/// Resolve the official Pajamas illustration for any API/network error message.
pub fn error_illustration_for_message(msg: &str) -> &'static str {
    extract_http_status(msg)
        .map(error_illustration_for_status)
        .unwrap_or("status/status-fail-md")
}

/// Render a Pajamas `GlEmptyState` bound to the HTTP error illustration matching `err_msg`.
pub fn render_error_empty_state(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    err_msg: &str,
    mode: GlEmptyStateMode,
    cx: &App,
) -> AnyElement {
    GlEmptyState::new(id, title)
        .description(err_msg.to_string())
        .illustration(error_illustration_for_message(err_msg))
        .mode(mode)
        .render(cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_all_http_error_codes_and_keywords_to_pajamas_illustrations() {
        assert_eq!(error_illustration_for_message("GitLab API 403 Forbidden"), "error/error-403-lg");
        assert_eq!(error_illustration_for_message("HTTP 404 Not Found"), "error/error-404-lg");
        assert_eq!(error_illustration_for_message("409 Conflict: branch diverged"), "error/error-409-lg");
        assert_eq!(error_illustration_for_message("422 Unprocessable Entity"), "error/error-422-lg");
        assert_eq!(error_illustration_for_message("Rate limit exceeded (429)"), "error/error-429-lg");
        assert_eq!(error_illustration_for_message("500 Internal Server Error"), "error/error-500-lg");
        assert_eq!(error_illustration_for_message("502 Bad Gateway"), "error/error-502-lg");
        assert_eq!(error_illustration_for_message("503 Service Unavailable"), "error/error-503-lg");
        assert_eq!(error_illustration_for_message("Connection refused on port 4040"), "status/status-fail-md");
    }
}
