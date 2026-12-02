use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use reqwest_websocket::{CloseCode, Message, WebSocket};
use tokio::sync::mpsc;

use super::actor_frames::{
    handle_text, send_subscribe, send_unsubscribe, sync_subscriptions, SessionState,
};
use super::actor_state::ActorState;
use super::hub::HubCmd;

const IDLE_CLOSE_GRACE: Duration = Duration::from_millis(150);

pub(super) enum SessionExit {
    Idle,
    Halted,
    Disconnected { healthy: bool },
    FloodDisconnect,
}

enum CmdOutcome {
    Continue,
    Exit(SessionExit),
}

async fn close_ws(ws: &mut WebSocket, code: CloseCode, reason: &str) {
    let _ = ws
        .send(Message::Close {
            code,
            reason: reason.to_owned(),
        })
        .await;
    let _ = SinkExt::close(ws).await;
}

pub(super) async fn run_session(
    actor: &mut ActorState,
    mut ws: WebSocket,
    cmd_rx: &mut mpsc::UnboundedReceiver<HubCmd>,
) -> SessionExit {
    let mut session = SessionState::new(Instant::now());
    let mut idle_close_at: Option<Instant> = None;

    loop {
        let deadline = session.last_inbound_at + actor.config.ping_timeout;
        let mut next_wake = deadline.min(actor.next_upgrade_probe_at);
        if let Some(at) = idle_close_at {
            next_wake = next_wake.min(at);
        }

        tokio::select! {
            cmd = cmd_rx.recv() => {
                let Some(cmd) = cmd else {
                    close_ws(&mut ws, CloseCode::Normal, "").await;
                    return SessionExit::Idle;
                };
                if let CmdOutcome::Exit(exit) = handle_cmd(actor, &mut session, &mut ws, cmd, &mut idle_close_at).await {
                    return exit;
                }
            }
            msg = ws.next() => {
                if let Some(exit) = handle_ws_msg(actor, &mut session, &mut ws, msg).await {
                    return exit;
                }
            }
            _ = tokio::time::sleep_until(tokio::time::Instant::from_std(next_wake)) => {
                if let Some(exit) = handle_timer(actor, &mut session, &mut ws, idle_close_at).await {
                    return exit;
                }
            }
        }
    }
}

async fn handle_ws_msg(
    actor: &mut ActorState,
    session: &mut SessionState,
    ws: &mut WebSocket,
    msg: Option<Result<Message, reqwest_websocket::Error>>,
) -> Option<SessionExit> {
    match msg {
        Some(Ok(Message::Text(text))) => {
            if !session.record_frame(actor.config.max_frames_per_sec) {
                close_ws(ws, CloseCode::Policy, "rate limit").await;
                return Some(SessionExit::FloodDisconnect);
            }
            handle_text(actor, session, ws, &text).await
        }
        Some(Ok(Message::Ping(data))) => {
            if !session.record_frame(actor.config.max_frames_per_sec) {
                close_ws(ws, CloseCode::Policy, "rate limit").await;
                return Some(SessionExit::FloodDisconnect);
            }
            if ws.send(Message::Pong(data)).await.is_err() {
                return Some(SessionExit::Disconnected {
                    healthy: session.is_healthy(actor.config.healthy_reset_window),
                });
            }
            None
        }
        Some(Ok(Message::Pong(_) | Message::Binary(_))) => {
            if !session.record_frame(actor.config.max_frames_per_sec) {
                close_ws(ws, CloseCode::Policy, "rate limit").await;
                return Some(SessionExit::FloodDisconnect);
            }
            None
        }
        Some(Ok(Message::Close { .. })) | Some(Err(_)) | None => {
            Some(SessionExit::Disconnected {
                healthy: session.is_healthy(actor.config.healthy_reset_window),
            })
        }
    }
}

async fn handle_timer(
    actor: &mut ActorState,
    session: &mut SessionState,
    ws: &mut WebSocket,
    idle_close_at: Option<Instant>,
) -> Option<SessionExit> {
    let now = Instant::now();
    if idle_close_at.is_some_and(|at| now >= at) && actor.leases.is_empty() {
        close_ws(ws, CloseCode::Normal, "").await;
        return Some(SessionExit::Idle);
    }
    if now >= session.last_inbound_at + actor.config.ping_timeout {
        close_ws(ws, CloseCode::Normal, "ping timeout").await;
        return Some(SessionExit::Disconnected {
            healthy: session.is_healthy(actor.config.healthy_reset_window),
        });
    }
    if now >= actor.next_upgrade_probe_at {
        actor.next_upgrade_probe_at = now + actor.config.upgrade_probe_interval;
        if actor.run_upgrade_probe(false).await {
            return reconcile_after_probe(actor, session, ws).await;
        }
    }
    None
}

async fn reconcile_after_probe(
    actor: &mut ActorState,
    session: &mut SessionState,
    ws: &mut WebSocket,
) -> Option<SessionExit> {
    if !actor.capabilities.can_connect() {
        close_ws(ws, CloseCode::Normal, "").await;
        return Some(SessionExit::Disconnected { healthy: true });
    }
    if session.welcomed && sync_subscriptions(actor, session, ws).await.is_err() {
        return Some(SessionExit::Disconnected {
            healthy: session.is_healthy(actor.config.healthy_reset_window),
        });
    }
    None
}

async fn handle_cmd(
    actor: &mut ActorState,
    session: &mut SessionState,
    ws: &mut WebSocket,
    cmd: HubCmd,
    idle_close_at: &mut Option<Instant>,
) -> CmdOutcome {
    match cmd {
        HubCmd::Subscribe(topic) => {
            *idle_close_at = None;
            actor.add_lease(topic.clone());
            if session.welcomed && send_subscribe(actor, session, ws, &topic).await.is_err() {
                return CmdOutcome::Exit(SessionExit::Disconnected {
                    healthy: session.is_healthy(actor.config.healthy_reset_window),
                });
            }
        }
        HubCmd::Unsubscribe(topic) => {
            if actor.remove_lease(&topic) {
                if send_unsubscribe(actor, session, ws, &topic).await.is_err() {
                    return CmdOutcome::Exit(SessionExit::Disconnected {
                        healthy: session.is_healthy(actor.config.healthy_reset_window),
                    });
                }
                if actor.leases.is_empty() {
                    *idle_close_at = Some(Instant::now() + IDLE_CLOSE_GRACE);
                }
            }
        }
        HubCmd::UpgradeProbe => {
            if actor.run_upgrade_probe(true).await
                && let Some(exit) = reconcile_after_probe(actor, session, ws).await
            {
                return CmdOutcome::Exit(exit);
            }
        }
    }
    CmdOutcome::Continue
}
