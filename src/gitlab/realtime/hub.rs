use std::fmt;
use std::sync::Mutex;

use tokio::runtime::Handle;
use tokio::sync::{broadcast, mpsc, watch};
use tokio::task::JoinHandle;

use crate::gitlab::client::GitLab;

use super::actor::run_actor;
use super::events::{
    RealtimeConfig, RealtimeEvent, RealtimeStateSnapshot, TransportState, EVENT_CHANNEL_CAPACITY,
};
use super::topics::{CapabilityKind, RealtimeTopic};

pub(super) enum HubCmd {
    Subscribe(RealtimeTopic),
    Unsubscribe(RealtimeTopic),
    UpgradeProbe,
}

pub struct SubscriptionLease {
    topic: RealtimeTopic,
    cmd_tx: mpsc::UnboundedSender<HubCmd>,
}

impl SubscriptionLease {
    pub fn topic(&self) -> &RealtimeTopic {
        &self.topic
    }
}

impl fmt::Debug for SubscriptionLease {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SubscriptionLease")
            .field("topic", &self.topic)
            .finish()
    }
}

impl Drop for SubscriptionLease {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(HubCmd::Unsubscribe(self.topic.clone()));
    }
}

pub struct RealtimeHub {
    host: String,
    host_epoch: u64,
    cmd_tx: mpsc::UnboundedSender<HubCmd>,
    event_tx: broadcast::Sender<RealtimeEvent>,
    state_rx: watch::Receiver<RealtimeStateSnapshot>,
    actor_join: Mutex<Option<JoinHandle<()>>>,
}

impl RealtimeHub {
    pub fn new(client: GitLab, host_epoch: u64, handle: Handle) -> Self {
        Self::with_config(client, host_epoch, handle, RealtimeConfig::default())
    }

    pub fn with_config(
        client: GitLab,
        host_epoch: u64,
        handle: Handle,
        config: RealtimeConfig,
    ) -> Self {
        let host = client.host().to_owned();
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (event_tx, _) = broadcast::channel(EVENT_CHANNEL_CAPACITY);
        let (state_tx, state_rx) = watch::channel(RealtimeStateSnapshot::initial(host_epoch));
        let join = handle.spawn(run_actor(
            client,
            host_epoch,
            config,
            cmd_rx,
            state_tx,
            event_tx.clone(),
        ));
        Self {
            host,
            host_epoch,
            cmd_tx,
            event_tx,
            state_rx,
            actor_join: Mutex::new(Some(join)),
        }
    }

    pub fn host_epoch(&self) -> u64 {
        self.host_epoch
    }

    pub fn subscribe(&self, topic: RealtimeTopic) -> SubscriptionLease {
        let _ = self.cmd_tx.send(HubCmd::Subscribe(topic.clone()));
        SubscriptionLease {
            topic,
            cmd_tx: self.cmd_tx.clone(),
        }
    }

    pub fn events(&self) -> broadcast::Receiver<RealtimeEvent> {
        self.event_tx.subscribe()
    }

    pub fn state_watch(&self) -> watch::Receiver<RealtimeStateSnapshot> {
        self.state_rx.clone()
    }

    pub fn snapshot(&self) -> RealtimeStateSnapshot {
        self.state_rx.borrow().clone()
    }

    pub fn transport_state(&self) -> TransportState {
        self.state_rx.borrow().transport
    }

    pub fn is_topic_live(&self, topic: &RealtimeTopic) -> bool {
        self.state_rx.borrow().is_topic_live(topic)
    }

    pub fn capability_supported(&self, cap: CapabilityKind) -> bool {
        self.state_rx.borrow().supported_capabilities.contains(&cap)
    }

    pub fn trigger_upgrade_probe(&self) {
        let _ = self.cmd_tx.send(HubCmd::UpgradeProbe);
    }
}

impl fmt::Debug for RealtimeHub {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let snap = self.state_rx.borrow();
        f.debug_struct("RealtimeHub")
            .field("host", &self.host)
            .field("host_epoch", &self.host_epoch)
            .field("transport", &snap.transport)
            .field("confirmed_topics", &snap.confirmed_topics.len())
            .finish()
    }
}

impl Drop for RealtimeHub {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.actor_join.lock()
            && let Some(join) = guard.take()
        {
            join.abort();
        }
    }
}
