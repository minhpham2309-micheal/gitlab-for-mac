use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use futures_util::SinkExt;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::Message as TungMsg;

use gitlab_for_mac::config::HostAuth;
use gitlab_for_mac::gitlab::realtime::{build_cable_endpoint, connect_cable};
use gitlab_for_mac::gitlab::GitLab;

/// Isolated single-threaded test binary verifying that loopback WebSocket handshakes and
/// `/api/v4/version` probes bypass `HTTP_PROXY` via `.no_proxy()`.
#[tokio::test(flavor = "current_thread")]
async fn loopback_ws_and_version_bypass_http_proxy() {
    let proxy_hits = Arc::new(AtomicUsize::new(0));
    let proxy_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let proxy_addr = proxy_listener.local_addr().unwrap();
    let proxy_hits_bg = Arc::clone(&proxy_hits);
    let proxy_task = tokio::spawn(async move {
        while let Ok((mut s, _)) = proxy_listener.accept().await {
            proxy_hits_bg.fetch_add(1, Ordering::SeqCst);
            let _ = s
                .write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 5\r\nConnection: close\r\n\r\nproxy")
                .await;
            let _ = s.shutdown().await;
        }
    });

    let srv_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let srv_addr = srv_listener.local_addr().unwrap();
    let srv_task = tokio::spawn(async move {
        while let Ok((mut s, _)) = srv_listener.accept().await {
            tokio::spawn(async move {
                let mut peek = [0u8; 512];
                let Ok(n) = s.peek(&mut peek).await else { return; };
                let head = String::from_utf8_lossy(&peek[..n]);
                if head.contains("/api/v4/version") {
                    let mut drain = [0u8; 1024];
                    let _ = s.read(&mut drain).await;
                    let body = r#"{"version":"18.6.0-ee","revision":"abc"}"#;
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _ = s.write_all(resp.as_bytes()).await;
                    let _ = s.shutdown().await;
                } else if head.contains("/-/cable") {
                    #[allow(clippy::result_large_err)]
                    let cb = |req: &Request, mut resp: Response| -> Result<Response, ErrorResponse> {
                        if let Some(p) = req.headers().get("sec-websocket-protocol") {
                            resp.headers_mut().insert("sec-websocket-protocol", p.clone());
                        }
                        Ok(resp)
                    };
                    if let Ok(mut ws) = tokio_tungstenite::accept_hdr_async(s, cb).await {
                        let _ = ws.send(TungMsg::Text(r#"{"type":"welcome"}"#.into())).await;
                        let _ = ws.close(None).await;
                    }
                }
            });
        }
    });

    let prev_proxy = std::env::var_os("HTTP_PROXY");
    // SAFETY: single-test, current_thread binary — no other threads exist during env mutation.
    unsafe { std::env::set_var("HTTP_PROXY", format!("http://{proxy_addr}")); }

    let auth = HostAuth {
        hostname: format!("127.0.0.1:{}", srv_addr.port()),
        api_host: format!("127.0.0.1:{}", srv_addr.port()),
        api_protocol: "http".into(),
        token: "test-bearer-noproxy-01".into(),
        user: Some("alice".into()),
    };
    let client = GitLab::new(auth).unwrap();
    let ver = client.server_version().await.expect("/version must bypass HTTP_PROXY on loopback");
    assert_eq!((ver.major, ver.minor), (Some(18), Some(6)));

    let ep = build_cable_endpoint(&client).unwrap();
    let ws = connect_cable(&client, &ep).await.expect("WS handshake must bypass HTTP_PROXY on loopback");
    drop(ws);

    assert_eq!(proxy_hits.load(Ordering::SeqCst), 0, "HTTP_PROXY sink must receive 0 loopback requests");

    unsafe {
        match prev_proxy {
            Some(v) => std::env::set_var("HTTP_PROXY", v),
            None => std::env::remove_var("HTTP_PROXY"),
        }
    }
    proxy_task.abort();
    srv_task.abort();
}
