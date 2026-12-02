use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use futures_util::SinkExt;
use reqwest_websocket::{Message, WebSocket};

use super::actor_conn::SessionExit;
use super::actor_state::ActorState;
use super::events::{RealtimeEvent, TransportState};
use super::protocol::{
    decode_frame, encode_subscribe, encode_unsubscribe, parse_topic_message, ActionCableFrame,
    ParsedTopicMessage,
};
use super::rt_debug;
use super::topics::{CapabilityKind, RealtimeTopic};

pub(super) struct SessionState {
    pub(super) topic_to_id: HashMap<RealtimeTopic, String>,
    pub(super) id_to_topic: HashMap<String, RealtimeTopic>,
    pub(super) rejected_this_conn: HashSet<RealtimeTopic>,
    pub(super) welcomed: bool,
    pub(super) connected_at: Instant,
    pub(super) last_inbound_at: Instant,
    window_start: Instant,
    frames_in_window: u32,
}

impl SessionState {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            topic_to_id: HashMap::new(),
            id_to_topic: HashMap::new(),
            rejected_this_conn: HashSet::new(),
            welcomed: false,
            connected_at: now,
            last_inbound_at: now,
            window_start: now,
            frames_in_window: 0,
        }
    }

    pub(super) fn is_healthy(&self, window: Duration) -> bool {
        self.welcomed && self.connected_at.elapsed() >= window
    }

    pub(super) fn record_frame(&mut self, max_per_sec: u32) -> bool {
        let now = Instant::now();
        self.last_inbound_at = now;
        if now.saturating_duration_since(self.window_start) >= Duration::from_secs(1) {
            self.window_start = now;
            self.frames_in_window = 0;
        }
        self.frames_in_window = self.frames_in_window.saturating_add(1);
        self.frames_in_window <= max_per_sec
    }
}

pub(super) async fn send_subscribe(
    actor: &mut ActorState,
    session: &mut SessionState,
    ws: &mut WebSocket,
    topic: &RealtimeTopic,
) -> Result<(), ()> {
    if session.topic_to_id.contains_key(topic)
        || session.rejected_this_conn.contains(topic)
        || !actor.capabilities.is_supported(topic.capability())
    {
        return Ok(());
    }
    let id = topic.identifier_json(&actor.next_nonce());
    ws.send(Message::Text(encode_subscribe(&id))).await.map_err(|_| ())?;
    session.topic_to_id.insert(topic.clone(), id.clone());
    session.id_to_topic.insert(id, topic.clone());
    Ok(())
}

pub(super) async fn send_unsubscribe(
    actor: &ActorState,
    session: &mut SessionState,
    ws: &mut WebSocket,
    topic: &RealtimeTopic,
) -> Result<(), ()> {
    let Some(id) = session.topic_to_id.remove(topic) else { return Ok(()); };
    session.id_to_topic.remove(&id);
    actor.publish_confirmed(topic.clone(), false, false);
    ws.send(Message::Text(encode_unsubscribe(&id))).await.map_err(|_| ())
}

pub(super) async fn sync_subscriptions(
    actor: &mut ActorState,
    session: &mut SessionState,
    ws: &mut WebSocket,
) -> Result<(), ()> {
    let drop_topics: Vec<_> = session
        .topic_to_id
        .keys()
        .filter(|t| !actor.leases.contains_key(*t) || !actor.capabilities.is_supported(t.capability()))
        .cloned()
        .collect();
    for topic in drop_topics {
        send_unsubscribe(actor, session, ws, &topic).await?;
    }
    let desired: Vec<_> = actor.leases.keys().cloned().collect();
    for topic in desired {
        send_subscribe(actor, session, ws, &topic).await?;
    }
    Ok(())
}

async fn unsubscribe_capability(
    actor: &ActorState,
    session: &mut SessionState,
    ws: &mut WebSocket,
    cap: CapabilityKind,
) -> Result<(), ()> {
    let topics: Vec<_> = session
        .topic_to_id
        .keys()
        .filter(|t| t.capability() == cap)
        .cloned()
        .collect();
    for topic in topics {
        send_unsubscribe(actor, session, ws, &topic).await?;
    }
    Ok(())
}

pub(super) async fn handle_text(
    actor: &mut ActorState,
    session: &mut SessionState,
    ws: &mut WebSocket,
    text: &str,
) -> Option<SessionExit> {
    let frame = decode_frame(text)?;
    match frame {
        ActionCableFrame::Welcome => {
            session.welcomed = true;
            session.connected_at = Instant::now();
            actor.publish_transport(TransportState::Connected);
            if actor.has_connected_once {
                let _ = actor.event_tx.send(RealtimeEvent::Reconnected {
                    host_epoch: actor.host_epoch,
                });
            }
            actor.has_connected_once = true;
            if sync_subscriptions(actor, session, ws).await.is_err() {
                return Some(SessionExit::Disconnected { healthy: false });
            }
        }
        ActionCableFrame::Ping | ActionCableFrame::Unknown => {}
        ActionCableFrame::ConfirmSubscription { identifier } => {
            if let Some(topic) = session.id_to_topic.get(&identifier).cloned() {
                actor.publish_confirmed(topic, true, false);
            }
        }
        ActionCableFrame::RejectSubscription { identifier } => {
            if let Some(topic) = session.id_to_topic.remove(&identifier) {
                session.topic_to_id.remove(&topic);
                session.rejected_this_conn.insert(topic.clone());
                actor.publish_confirmed(topic, false, true);
            }
        }
        ActionCableFrame::Disconnect { reconnect, .. } => {
            return Some(if reconnect {
                SessionExit::Disconnected {
                    healthy: session.is_healthy(actor.config.healthy_reset_window),
                }
            } else {
                SessionExit::Halted
            });
        }
        ActionCableFrame::Message { identifier, payload } => {
            let topic = session.id_to_topic.get(&identifier).cloned()?;
            match parse_topic_message(actor.host_epoch, &topic, &payload) {
                ParsedTopicMessage::Event(ev) => {
                    rt_debug!("epoch={} event={:?}", actor.host_epoch, ev);
                    let _ = actor.event_tx.send(ev);
                }
                ParsedTopicMessage::SchemaError(_) => {
                    let cap = topic.capability();
                    rt_debug!("epoch={} schema_unsupported={:?}", actor.host_epoch, cap);
                    if actor.capabilities.on_schema_unknown(cap, Instant::now()) {
                        actor.publish_capabilities();
                    }
                    if unsubscribe_capability(actor, session, ws, cap).await.is_err() {
                        return Some(SessionExit::Disconnected {
                            healthy: session.is_healthy(actor.config.healthy_reset_window),
                        });
                    }
                }
                ParsedTopicMessage::OtherError(_) => {
                    actor.publish_confirmed(topic, false, true);
                }
                ParsedTopicMessage::Ignore => {}
            }
        }
    }
    None
}
