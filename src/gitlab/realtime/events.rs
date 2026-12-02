use std::collections::HashSet;
use std::time::Duration;

use super::topics::{CapabilityKind, RealtimeTopic};

pub const EVENT_CHANNEL_CAPACITY: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportState {
    Idle,
    Connecting,
    Connected,
    Degraded,
    Halted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IssuableFieldKind {
    Title,
    Description,
    Assignees,
    Labels,
    Milestone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealtimeStateSnapshot {
    pub host_epoch: u64,
    pub transport: TransportState,
    pub confirmed_topics: HashSet<RealtimeTopic>,
    pub supported_capabilities: HashSet<CapabilityKind>,
    pub capability_rev: u64,
}

impl RealtimeStateSnapshot {
    pub fn initial(host_epoch: u64) -> Self {
        Self {
            host_epoch,
            transport: TransportState::Idle,
            confirmed_topics: HashSet::new(),
            supported_capabilities: CapabilityKind::ALL.into_iter().collect(),
            capability_rev: 0,
        }
    }

    pub fn is_topic_live(&self, topic: &RealtimeTopic) -> bool {
        self.transport == TransportState::Connected && self.confirmed_topics.contains(topic)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RealtimeEvent {
    PipelineUpdated {
        host_epoch: u64,
        project_id: Option<u64>,
        pipeline_id: u64,
        status: String,
    },
    JobStatusUpdated {
        host_epoch: u64,
        job_id: u64,
        status: String,
    },
    CiStageUpdated {
        host_epoch: u64,
        stage_id: u64,
        status: Option<String>,
    },
    PipelineScheduleUpdated {
        host_epoch: u64,
        project_id: u64,
        schedule_id: Option<u64>,
    },
    MrPipelineCreationUpdated {
        host_epoch: u64,
        mr_id: u64,
        creating: bool,
        pipeline_id: Option<u64>,
    },
    MrMergeStatusUpdated {
        host_epoch: u64,
        mr_id: u64,
    },
    MrApprovalStateUpdated {
        host_epoch: u64,
        mr_id: u64,
    },
    MrReviewersUpdated {
        host_epoch: u64,
        mr_id: u64,
    },
    MrDiffGenerated {
        host_epoch: u64,
        mr_id: u64,
    },
    IssuableMetadataUpdated {
        host_epoch: u64,
        issuable_id: u64,
        field: IssuableFieldKind,
    },
    IssuableTodoUpdated {
        host_epoch: u64,
        issuable_id: u64,
    },
    UserMergeRequestUpdated {
        host_epoch: u64,
        user_id: u64,
        mr_id: Option<u64>,
    },
    WorkItemUpdated {
        host_epoch: u64,
        work_item_id: u64,
    },
    NamespaceWorkItemChanged {
        host_epoch: u64,
        namespace_gid: String,
        work_item_id: Option<u64>,
    },
    NoteableNotesUpdated {
        host_epoch: u64,
        project_id: u64,
        noteable_id: u64,
    },
    TopicStateChanged {
        host_epoch: u64,
        topic: RealtimeTopic,
        confirmed: bool,
    },
    TransportStateChanged {
        host_epoch: u64,
        state: TransportState,
    },
    CapabilityChanged {
        host_epoch: u64,
    },
    Reconnected {
        host_epoch: u64,
    },
}

impl RealtimeEvent {
    pub fn host_epoch(&self) -> u64 {
        match self {
            Self::PipelineUpdated { host_epoch, .. }
            | Self::JobStatusUpdated { host_epoch, .. }
            | Self::CiStageUpdated { host_epoch, .. }
            | Self::PipelineScheduleUpdated { host_epoch, .. }
            | Self::MrPipelineCreationUpdated { host_epoch, .. }
            | Self::MrMergeStatusUpdated { host_epoch, .. }
            | Self::MrApprovalStateUpdated { host_epoch, .. }
            | Self::MrReviewersUpdated { host_epoch, .. }
            | Self::MrDiffGenerated { host_epoch, .. }
            | Self::IssuableMetadataUpdated { host_epoch, .. }
            | Self::IssuableTodoUpdated { host_epoch, .. }
            | Self::UserMergeRequestUpdated { host_epoch, .. }
            | Self::WorkItemUpdated { host_epoch, .. }
            | Self::NamespaceWorkItemChanged { host_epoch, .. }
            | Self::NoteableNotesUpdated { host_epoch, .. }
            | Self::TopicStateChanged { host_epoch, .. }
            | Self::TransportStateChanged { host_epoch, .. }
            | Self::CapabilityChanged { host_epoch }
            | Self::Reconnected { host_epoch } => *host_epoch,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RealtimeConfig {
    pub ping_timeout: Duration,
    pub upgrade_probe_interval: Duration,
    pub manual_probe_cooldown: Duration,
    pub anti_flap_cooldown: Duration,
    pub healthy_reset_window: Duration,
    pub base_backoff: Duration,
    pub max_backoff: Duration,
    pub max_frames_per_sec: u32,
}

impl Default for RealtimeConfig {
    fn default() -> Self {
        Self {
            ping_timeout: Duration::from_secs(15),
            upgrade_probe_interval: Duration::from_secs(30 * 60),
            manual_probe_cooldown: Duration::from_secs(5 * 60),
            anti_flap_cooldown: Duration::from_secs(5 * 60),
            healthy_reset_window: Duration::from_secs(10),
            base_backoff: Duration::from_secs(1),
            max_backoff: Duration::from_secs(60),
            max_frames_per_sec: 64,
        }
    }
}
