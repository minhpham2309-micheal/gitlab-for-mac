use std::collections::HashMap;
use std::time::Instant;

use tokio::sync::{broadcast, mpsc, watch};

use crate::gitlab::client::GitLab;

use super::actor_conn::{run_session, SessionExit};
use super::actor_state::ActorState;
use super::capabilities::CapabilityMatrix;
use super::events::{RealtimeConfig, RealtimeEvent, RealtimeStateSnapshot, TransportState};
use super::hub::HubCmd;
use super::rt_debug;
use super::transport::{connect_cable, RealtimeError};
use super::url::{build_cable_endpoint, CableEndpoint};

pub(super) async fn run_actor(
    client: GitLab,
    host_epoch: u64,
    config: RealtimeConfig,
    mut cmd_rx: mpsc::UnboundedReceiver<HubCmd>,
    state_tx: watch::Sender<RealtimeStateSnapshot>,
    event_tx: broadcast::Sender<RealtimeEvent>,
) {
    let endpoint: Result<CableEndpoint, RealtimeError> =
        build_cable_endpoint(&client).map_err(|e| RealtimeError::InvalidEndpoint(e.to_string()));
    let now = Instant::now();
    let mut actor = ActorState {
        client,
        host_epoch,
        capabilities: CapabilityMatrix::new(config.anti_flap_cooldown),
        next_upgrade_probe_at: now + config.upgrade_probe_interval,
        config,
        leases: HashMap::new(),
        state_tx,
        event_tx,
        version_checked: false,
        has_connected_once: false,
        halted: endpoint.is_err(),
        backoff_attempt: 0,
        last_manual_probe: None,
        next_connect_at: None,
        nonce_seq: 0,
    };
    if actor.halted {
        actor.publish_transport(TransportState::Halted);
    }

    loop {
        if let Ok(ep) = &endpoint
            && !actor.halted
            && !actor.leases.is_empty()
            && actor.next_connect_at.is_some_and(|at| Instant::now() >= at)
        {
            actor.next_connect_at = None;
            if !actor.version_checked {
                actor.probe_server_version(Instant::now(), true).await;
            }
            if !actor.capabilities.can_connect() {
                actor.publish_transport(TransportState::Degraded);
                continue;
            }
            actor.publish_transport(TransportState::Connecting);
            match connect_cable(&actor.client, ep).await {
                Ok(ws) => {
                    actor.capabilities.on_connected();
                    let exit = run_session(&mut actor, ws, &mut cmd_rx).await;
                    handle_session_exit(&mut actor, exit).await;
                    continue;
                }
                Err(err) => {
                    handle_connect_error(&mut actor, err).await;
                    continue;
                }
            }
        }

        let wake_at = match actor.next_connect_at {
            Some(c) if c < actor.next_upgrade_probe_at => c,
            _ => actor.next_upgrade_probe_at,
        };
        tokio::select! {
            cmd = cmd_rx.recv() => {
                let Some(cmd) = cmd else { break; };
                handle_idle_cmd(&mut actor, cmd, endpoint.is_ok()).await;
            }
            _ = tokio::time::sleep_until(tokio::time::Instant::from_std(wake_at)) => {
                if Instant::now() >= actor.next_upgrade_probe_at {
                    actor.next_upgrade_probe_at = Instant::now() + actor.config.upgrade_probe_interval;
                    if endpoint.is_ok() && !actor.leases.is_empty() {
                        actor.run_upgrade_probe(false).await;
                    }
                }
            }
        }
    }
}

async fn handle_idle_cmd(actor: &mut ActorState, cmd: HubCmd, endpoint_ok: bool) {
    match cmd {
        HubCmd::Subscribe(topic) => {
            let was_empty = actor.leases.is_empty();
            actor.add_lease(topic);
            if was_empty && endpoint_ok && !actor.halted {
                actor.next_connect_at = Some(Instant::now());
            }
        }
        HubCmd::Unsubscribe(topic) => {
            actor.remove_lease(&topic);
            if actor.leases.is_empty() && !actor.halted {
                actor.next_connect_at = None;
                actor.publish_transport(TransportState::Idle);
            }
        }
        HubCmd::UpgradeProbe => {
            if endpoint_ok {
                actor.run_upgrade_probe(true).await;
            }
        }
    }
}

async fn handle_connect_error(actor: &mut ActorState, err: RealtimeError) {
    let now = Instant::now();
    rt_debug!("epoch={} connect_error={}", actor.host_epoch, err);
    match err {
        RealtimeError::HandshakeStatus(status) => {
            if matches!(status, 401 | 403 | 404) {
                actor.probe_server_version(now, false).await;
            }
            if actor.capabilities.on_handshake_status(status, now) {
                actor.publish_capabilities();
            }
        }
        RealtimeError::RedirectBlocked(_) => {
            if actor.capabilities.on_handshake_status(403, now) {
                actor.publish_capabilities();
            }
        }
        RealtimeError::InvalidEndpoint(_) => {
            actor.halted = true;
            actor.publish_transport(TransportState::Halted);
            return;
        }
        RealtimeError::Transport(_) => {}
    }
    actor.publish_transport(TransportState::Degraded);
    schedule_backoff(actor);
}

async fn handle_session_exit(actor: &mut ActorState, exit: SessionExit) {
    match exit {
        SessionExit::Idle => {
            actor.backoff_attempt = 0;
            actor.next_connect_at = None;
            actor.publish_transport(TransportState::Idle);
        }
        SessionExit::Halted => {
            actor.halted = true;
            actor.next_connect_at = None;
            actor.publish_transport(TransportState::Halted);
        }
        SessionExit::Disconnected { healthy } => {
            if healthy {
                actor.backoff_attempt = 0;
            }
            actor.publish_transport(TransportState::Degraded);
            if !actor.leases.is_empty() {
                actor.probe_server_version(Instant::now(), false).await;
            }
            schedule_backoff(actor);
        }
        SessionExit::FloodDisconnect => {
            actor.publish_transport(TransportState::Degraded);
            schedule_backoff(actor);
        }
    }
}

fn schedule_backoff(actor: &mut ActorState) {
    if !actor.leases.is_empty() && actor.capabilities.can_connect() && !actor.halted {
        let delay = actor.compute_backoff();
        actor.backoff_attempt = actor.backoff_attempt.saturating_add(1);
        actor.next_connect_at = Some(Instant::now() + delay);
    }
}
