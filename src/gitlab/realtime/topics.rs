use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CapabilityKind {
    CiPipelineStatuses,
    CiPipelineStatus,
    CiJobStatus,
    MrMergeStatus,
    MrApprovalState,
    MrReviewers,
    MrDiffGenerated,
    NoteableNotes,
}

impl CapabilityKind {
    pub const ALL: [Self; 8] = [
        Self::CiPipelineStatuses,
        Self::CiPipelineStatus,
        Self::CiJobStatus,
        Self::MrMergeStatus,
        Self::MrApprovalState,
        Self::MrReviewers,
        Self::MrDiffGenerated,
        Self::NoteableNotes,
    ];

    pub fn min_version(self) -> (u64, u64) {
        match self {
            Self::CiPipelineStatuses => (18, 6),
            Self::CiPipelineStatus => (17, 10),
            Self::CiJobStatus
            | Self::MrMergeStatus
            | Self::MrApprovalState
            | Self::MrReviewers
            | Self::MrDiffGenerated
            | Self::NoteableNotes => (16, 7),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RealtimeTopic {
    CiPipelineStatuses {
        project_id: u64,
    },
    CiPipelineStatus {
        pipeline_id: u64,
    },
    CiJobStatus {
        job_id: u64,
    },
    MrMergeStatus {
        mr_id: u64,
    },
    MrApprovalState {
        mr_id: u64,
    },
    MrReviewers {
        mr_id: u64,
    },
    MrDiffGenerated {
        mr_id: u64,
    },
    NoteableNotes {
        project_id: u64,
        noteable_type: &'static str,
        noteable_id: u64,
    },
}

const Q_CI_PIPELINE_STATUSES: &str = "subscription ciPipelineStatusesUpdated($projectId: ProjectID) { ciPipelineStatusesUpdated(projectId: $projectId) { id status } }";
const Q_CI_PIPELINE_STATUS: &str = "subscription ciPipelineStatusUpdated($pipelineId: CiPipelineID!) { ciPipelineStatusUpdated(pipelineId: $pipelineId) { id status } }";
const Q_CI_JOB_STATUS: &str = "subscription ciJobStatusUpdated($jobId: CiBuildID!) { ciJobStatusUpdated(jobId: $jobId) { id status } }";
const Q_MR_MERGE_STATUS: &str = "subscription mrMergeStatusUpdated($issuableId: IssuableID!) { mergeRequestMergeStatusUpdated(issuableId: $issuableId) { ... on MergeRequest { id } } }";
const Q_MR_APPROVAL_STATE: &str = "subscription mrApprovalStateUpdated($issuableId: IssuableID!) { mergeRequestApprovalStateUpdated(issuableId: $issuableId) { ... on MergeRequest { id } } }";
const Q_MR_REVIEWERS: &str = "subscription mrReviewersUpdated($issuableId: IssuableID!) { mergeRequestReviewersUpdated(issuableId: $issuableId) { ... on MergeRequest { id } } }";
const Q_MR_DIFF_GENERATED: &str = "subscription mrDiffGenerated($issuableId: IssuableID!) { mergeRequestDiffGenerated(issuableId: $issuableId) { ... on MergeRequest { id } } }";

pub fn project_gid(project_id: u64) -> String {
    format!("gid://gitlab/Project/{project_id}")
}

pub fn pipeline_gid(pipeline_id: u64) -> String {
    format!("gid://gitlab/Ci::Pipeline/{pipeline_id}")
}

pub fn job_gid(job_id: u64) -> String {
    format!("gid://gitlab/Ci::Build/{job_id}")
}

pub fn merge_request_gid(mr_id: u64) -> String {
    format!("gid://gitlab/MergeRequest/{mr_id}")
}

pub fn parse_gid_numeric_id(gid: &str) -> Option<u64> {
    gid.rsplit('/').next()?.parse::<u64>().ok()
}

impl RealtimeTopic {
    pub fn capability(&self) -> CapabilityKind {
        match self {
            Self::CiPipelineStatuses { .. } => CapabilityKind::CiPipelineStatuses,
            Self::CiPipelineStatus { .. } => CapabilityKind::CiPipelineStatus,
            Self::CiJobStatus { .. } => CapabilityKind::CiJobStatus,
            Self::MrMergeStatus { .. } => CapabilityKind::MrMergeStatus,
            Self::MrApprovalState { .. } => CapabilityKind::MrApprovalState,
            Self::MrReviewers { .. } => CapabilityKind::MrReviewers,
            Self::MrDiffGenerated { .. } => CapabilityKind::MrDiffGenerated,
            Self::NoteableNotes { .. } => CapabilityKind::NoteableNotes,
        }
    }

    pub fn identifier_value(&self, nonce: &str) -> Value {
        match self {
            Self::CiPipelineStatuses { project_id } => json!({
                "channel": "GraphqlChannel",
                "query": Q_CI_PIPELINE_STATUSES,
                "variables": { "projectId": project_gid(*project_id) },
                "operationName": "ciPipelineStatusesUpdated",
                "nonce": nonce,
            }),
            Self::CiPipelineStatus { pipeline_id } => json!({
                "channel": "GraphqlChannel",
                "query": Q_CI_PIPELINE_STATUS,
                "variables": { "pipelineId": pipeline_gid(*pipeline_id) },
                "operationName": "ciPipelineStatusUpdated",
                "nonce": nonce,
            }),
            Self::CiJobStatus { job_id } => json!({
                "channel": "GraphqlChannel",
                "query": Q_CI_JOB_STATUS,
                "variables": { "jobId": job_gid(*job_id) },
                "operationName": "ciJobStatusUpdated",
                "nonce": nonce,
            }),
            Self::MrMergeStatus { mr_id } => json!({
                "channel": "GraphqlChannel",
                "query": Q_MR_MERGE_STATUS,
                "variables": { "issuableId": merge_request_gid(*mr_id) },
                "operationName": "mrMergeStatusUpdated",
                "nonce": nonce,
            }),
            Self::MrApprovalState { mr_id } => json!({
                "channel": "GraphqlChannel",
                "query": Q_MR_APPROVAL_STATE,
                "variables": { "issuableId": merge_request_gid(*mr_id) },
                "operationName": "mrApprovalStateUpdated",
                "nonce": nonce,
            }),
            Self::MrReviewers { mr_id } => json!({
                "channel": "GraphqlChannel",
                "query": Q_MR_REVIEWERS,
                "variables": { "issuableId": merge_request_gid(*mr_id) },
                "operationName": "mrReviewersUpdated",
                "nonce": nonce,
            }),
            Self::MrDiffGenerated { mr_id } => json!({
                "channel": "GraphqlChannel",
                "query": Q_MR_DIFF_GENERATED,
                "variables": { "issuableId": merge_request_gid(*mr_id) },
                "operationName": "mrDiffGenerated",
                "nonce": nonce,
            }),
            Self::NoteableNotes {
                project_id,
                noteable_type,
                noteable_id,
            } => json!({
                "channel": "Noteable::NotesChannel",
                "project_id": project_id,
                "noteable_type": noteable_type,
                "noteable_id": noteable_id,
            }),
        }
    }

    pub fn identifier_json(&self, nonce: &str) -> String {
        self.identifier_value(nonce).to_string()
    }
}
