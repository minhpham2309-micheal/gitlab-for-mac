use std::fmt;
use std::time::Duration;

use reqwest::header::{AUTHORIZATION, ORIGIN};
use reqwest::{redirect, Client};
use reqwest_websocket::{RequestBuilderExt, WebSocket};
use tungstenite::protocol::WebSocketConfig;

use crate::gitlab::client::GitLab;
use crate::text_util::scrub_tokens;

use super::url::CableEndpoint;

pub const MAX_WS_MESSAGE_BYTES: usize = 512 * 1024;
pub const MAX_WS_FRAME_BYTES: usize = 256 * 1024;
pub const MAX_WS_WRITE_BUFFER_BYTES: usize = 512 * 1024;
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
pub const ACTION_CABLE_SUBPROTOCOL: &str = "actioncable-v1-json";

#[derive(Clone, PartialEq, Eq)]
pub enum RealtimeError {
    InvalidEndpoint(String),
    RedirectBlocked(u16),
    HandshakeStatus(u16),
    Transport(String),
}

impl fmt::Display for RealtimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEndpoint(msg) => write!(f, "invalid realtime endpoint: {msg}"),
            Self::RedirectBlocked(code) => {
                write!(f, "blocked WebSocket redirect (HTTP {code})")
            }
            Self::HandshakeStatus(code) => {
                write!(f, "WebSocket handshake rejected (HTTP {code})")
            }
            Self::Transport(msg) => write!(f, "WebSocket transport error: {msg}"),
        }
    }
}

impl fmt::Debug for RealtimeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RealtimeError({self})")
    }
}

impl std::error::Error for RealtimeError {}

pub fn ws_config() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(MAX_WS_MESSAGE_BYTES))
        .max_frame_size(Some(MAX_WS_FRAME_BYTES))
        .max_write_buffer_size(MAX_WS_WRITE_BUFFER_BYTES)
}

fn build_ws_http_client(is_loopback: bool) -> Result<Client, RealtimeError> {
    let mut builder = Client::builder()
        .user_agent("gitlab-for-mac/0.2")
        .http1_only()
        .redirect(redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10));
    if is_loopback {
        builder = builder.no_proxy();
    }
    builder
        .build()
        .map_err(|err| RealtimeError::Transport(scrub_tokens(&err.without_url().to_string(), None)))
}

fn map_ws_error(err: reqwest_websocket::Error, active_token: &str) -> RealtimeError {
    let cleaned = match err {
        reqwest_websocket::Error::Reqwest(req_err) => {
            scrub_tokens(&req_err.without_url().to_string(), Some(active_token))
        }
        other => scrub_tokens(&other.to_string(), Some(active_token)),
    };
    RealtimeError::Transport(cleaned)
}

pub async fn connect_cable(
    client: &GitLab,
    endpoint: &CableEndpoint,
) -> Result<WebSocket, RealtimeError> {
    let token = &client.auth().token;
    let http = build_ws_http_client(endpoint.is_loopback)?;
    let handshake = async {
        let resp = http
            .get(endpoint.cable_url.clone())
            .header(AUTHORIZATION, format!("Bearer {token}"))
            .header(ORIGIN, &endpoint.origin_header)
            .upgrade()
            .protocols([ACTION_CABLE_SUBPROTOCOL])
            .web_socket_config(ws_config())
            .send()
            .await
            .map_err(|err| map_ws_error(err, token))?;

        let status = resp.status();
        if status.is_redirection() {
            return Err(RealtimeError::RedirectBlocked(status.as_u16()));
        }
        if status != reqwest::StatusCode::SWITCHING_PROTOCOLS {
            return Err(RealtimeError::HandshakeStatus(status.as_u16()));
        }
        resp.into_websocket()
            .await
            .map_err(|err| map_ws_error(err, token))
    };
    tokio::time::timeout(HANDSHAKE_TIMEOUT, handshake)
        .await
        .map_err(|_| RealtimeError::Transport("WebSocket handshake timed out".into()))?
}
