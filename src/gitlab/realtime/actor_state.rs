use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tokio::sync::{broadcast, watch};

use crate::gitlab::client::GitLab;

use super::capabilities::CapabilityMatrix;
use super::events::{RealtimeConfig, RealtimeEvent, RealtimeStateSnapshot, TransportState};
use super::rt_debug;
use super::topics::{CapabilityKind, RealtimeTopic};

pub(super) struct ActorState {
    pub(super) client: GitLab,
    pub(super) host_epoch: u64,
    pub(super) config: RealtimeConfig,
    pub(super) capabilities: CapabilityMatrix,
    pub(super) leases: HashMap<RealtimeTopic, usize>,
    pub(super) state_tx: watch::Sender<RealtimeStateSnapshot>,
    pub(super) event_tx: broadcast::Sender<RealtimeEvent>,
    pub(super) version_checked: bool,
    pub(super) has_connected_once: bool,
    pub(super) halted: bool,
    pub(super) backoff_attempt: u32,
    pub(super) last_manual_probe: Option<Instant>,
    pub(super) next_connect_at: Option<Instant>,
    pub(super) next_upgrade_probe_at: Instant,
    pub(super) nonce_seq: u64,
}

impl ActorState {
    pub(super) fn publish_transport(&self, state: TransportState) {
        let mut changed = false;
        self.state_tx.send_modify(|snap| {
            if snap.transport != state {
                snap.transport = state;
                changed = true;
            }
            if state != TransportState::Connected && !snap.confirmed_topics.is_empty() {
                snap.confirmed_topics.clear();
            }
        });
        if changed {
            rt_debug!("epoch={} transport={:?}", self.host_epoch, state);
            let _ = self.event_tx.send(RealtimeEvent::TransportStateChanged {
                host_epoch: self.host_epoch,
                state,
            });
        }
    }

    pub(super) fn publish_capabilities(&self) {
        let supported: HashSet<CapabilityKind> = CapabilityKind::ALL
            .into_iter()
            .filter(|c| self.capabilities.is_supported(*c))
            .collect();
        self.state_tx.send_modify(|snap| {
            snap.supported_capabilities = supported;
            snap.capability_rev = snap.capability_rev.saturating_add(1);
        });
        let _ = self.event_tx.send(RealtimeEvent::CapabilityChanged {
            host_epoch: self.host_epoch,
        });
    }

    pub(super) fn publish_confirmed(&self, topic: RealtimeTopic, confirmed: bool, force_emit: bool) {
        let mut changed = false;
        self.state_tx.send_modify(|snap| {
            changed = if confirmed {
                snap.confirmed_topics.insert(topic.clone())
            } else {
                snap.confirmed_topics.remove(&topic)
            };
        });
        if changed || force_emit {
            rt_debug!("epoch={} topic={:?} confirmed={}", self.host_epoch, topic, confirmed);
            let _ = self.event_tx.send(RealtimeEvent::TopicStateChanged {
                host_epoch: self.host_epoch,
                topic,
                confirmed,
            });
        }
    }

    pub(super) fn add_lease(&mut self, topic: RealtimeTopic) {
        *self.leases.entry(topic).or_insert(0) += 1;
    }

    pub(super) fn remove_lease(&mut self, topic: &RealtimeTopic) -> bool {
        if let Some(count) = self.leases.get_mut(topic) {
            if *count > 1 {
                *count -= 1;
                return false;
            }
            self.leases.remove(topic);
            return true;
        }
        false
    }

    pub(super) fn next_nonce(&mut self) -> String {
        self.nonce_seq = self.nonce_seq.saturating_add(1);
        format!("n{}", self.nonce_seq)
    }

    pub(super) fn compute_backoff(&self) -> Duration {
        let shift = self.backoff_attempt.min(10);
        let mult = 1u32 << shift;
        let base_ms = self.config.base_backoff.as_millis() as u64;
        let max_ms = self.config.max_backoff.as_millis().max(1) as u64;
        let raw = base_ms.saturating_mul(u64::from(mult)).min(max_ms);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos() as u64)
            .unwrap_or(0);
        let jitter_pct = 75 + (nanos % 51);
        Duration::from_millis(((raw.saturating_mul(jitter_pct)) / 100).max(1))
    }

    pub(super) async fn probe_server_version(
        &mut self,
        now: Instant,
        bypass_hysteresis: bool,
    ) -> bool {
        self.version_checked = true;
        let ver = self.client.server_version().await.ok();
        rt_debug!(
            "epoch={} version={}",
            self.host_epoch,
            ver.as_ref().map_or("unknown", |v| v.version.as_str())
        );
        let changed = self
            .capabilities
            .apply_server_version(ver, now, bypass_hysteresis);
        if changed {
            self.publish_capabilities();
        }
        changed
    }

    pub(super) async fn run_upgrade_probe(&mut self, manual: bool) -> bool {
        let now = Instant::now();
        if manual
            && self
                .last_manual_probe
                .is_some_and(|t| now.saturating_duration_since(t) < self.config.manual_probe_cooldown)
        {
            return false;
        }
        let mut changed = self.probe_server_version(now, false).await;
        if self.capabilities.clear_proxy_block_for_probe(now, false) {
            self.publish_capabilities();
            changed = true;
        }
        if self.halted && self.capabilities.can_connect() {
            self.halted = false;
            changed = true;
        }
        if manual && (changed || self.capabilities.can_connect()) {
            self.last_manual_probe = Some(now);
        }
        if !self.leases.is_empty() && self.capabilities.can_connect() {
            self.backoff_attempt = 0;
            self.next_connect_at = Some(now);
        }
        changed
    }
}
