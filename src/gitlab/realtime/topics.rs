use serde_json::{json, Value};

use super::queries::{
    gql_id, issuable_gid, job_gid, merge_request_gid, pipeline_gid, project_gid, stage_gid,
    user_gid, work_item_gid, Q_CI_JOB_STATUS, Q_CI_PIPELINE_CREATION_REQUESTS,
    Q_CI_PIPELINE_SCHEDULE_STATUS, Q_CI_PIPELINE_STATUS, Q_CI_PIPELINE_STATUSES, Q_CI_STAGE_STATUS,
    Q_CI_STAGE_UPDATED, Q_ISSUABLE_ASSIGNEES, Q_ISSUABLE_DESCRIPTION, Q_ISSUABLE_LABELS,
    Q_ISSUABLE_MILESTONE, Q_ISSUABLE_TITLE, Q_ISSUABLE_TODO, Q_MR_APPROVAL_STATE,
    Q_MR_DIFF_GENERATED, Q_MR_MERGE_STATUS, Q_MR_REVIEWERS, Q_NAMESPACE_WORK_ITEM_CHANGES,
    Q_USER_MERGE_REQUEST, Q_WORK_ITEM_UPDATED,
};

pub use super::queries::{
    issue_gid, job_gid as ci_job_gid, merge_request_gid as mr_gid, parse_gid_numeric_id,
    pipeline_gid as ci_pipeline_gid, project_gid as gitlab_project_gid, stage_gid as ci_stage_gid,
    user_gid as gitlab_user_gid, work_item_gid as gitlab_work_item_gid,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CapabilityKind {
    CiPipelineStatuses,
    CiPipelineStatus,
    CiJobStatus,
    CiStageUpdated,
    CiStageStatus,
    CiPipelineScheduleStatus,
    CiPipelineCreationRequests,
    MrMergeStatus,
    MrApprovalState,
    MrReviewers,
    MrDiffGenerated,
    IssuableTitle,
    IssuableDescription,
    IssuableAssignees,
    IssuableLabels,
    IssuableMilestone,
    IssuableTodo,
    UserMergeRequest,
    WorkItemUpdated,
    NamespaceWorkItemChanges,
    NoteableNotes,
}

impl CapabilityKind {
    pub const ALL: [Self; 21] = [
        Self::CiPipelineStatuses,
        Self::CiPipelineStatus,
        Self::CiJobStatus,
        Self::CiStageUpdated,
        Self::CiStageStatus,
        Self::CiPipelineScheduleStatus,
        Self::CiPipelineCreationRequests,
        Self::MrMergeStatus,
        Self::MrApprovalState,
        Self::MrReviewers,
        Self::MrDiffGenerated,
        Self::IssuableTitle,
        Self::IssuableDescription,
        Self::IssuableAssignees,
        Self::IssuableLabels,
        Self::IssuableMilestone,
        Self::IssuableTodo,
        Self::UserMergeRequest,
        Self::WorkItemUpdated,
        Self::NamespaceWorkItemChanges,
        Self::NoteableNotes,
    ];

    pub fn min_version(self) -> (u64, u64) {
        match self {
            Self::NamespaceWorkItemChanges => (19, 3),
            Self::CiStageStatus => (18, 10),
            Self::CiStageUpdated => (18, 7),
            Self::CiPipelineStatuses => (18, 6),
            Self::CiPipelineScheduleStatus => (18, 4),
            Self::CiPipelineStatus => (17, 10),
            Self::UserMergeRequest => (17, 9),
            Self::CiPipelineCreationRequests => (17, 8),
            Self::IssuableTodo => (17, 5),
            Self::CiJobStatus
            | Self::MrMergeStatus
            | Self::MrApprovalState
            | Self::MrReviewers
            | Self::MrDiffGenerated
            | Self::IssuableTitle
            | Self::IssuableDescription
            | Self::IssuableAssignees
            | Self::IssuableLabels
            | Self::IssuableMilestone
            | Self::WorkItemUpdated
            | Self::NoteableNotes => (16, 7),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RealtimeTopic {
    CiPipelineStatuses { project_id: u64 },
    CiPipelineStatus { pipeline_id: u64 },
    CiJobStatus { job_id: u64 },
    CiStageUpdated { stage_id: u64 },
    CiStageStatus { stage_id: u64 },
    CiPipelineScheduleStatus { project_id: u64 },
    CiPipelineCreationRequests { mr_id: u64 },
    MrMergeStatus { mr_id: u64 },
    MrApprovalState { mr_id: u64 },
    MrReviewers { mr_id: u64 },
    MrDiffGenerated { mr_id: u64 },
    IssuableTitle { issuable_type: &'static str, issuable_id: u64 },
    IssuableDescription { issuable_type: &'static str, issuable_id: u64 },
    IssuableAssignees { issuable_type: &'static str, issuable_id: u64 },
    IssuableLabels { issuable_type: &'static str, issuable_id: u64 },
    IssuableMilestone { issuable_type: &'static str, issuable_id: u64 },
    IssuableTodo { issuable_type: &'static str, issuable_id: u64 },
    UserMergeRequest { user_id: u64 },
    WorkItemUpdated { work_item_id: u64 },
    NamespaceWorkItemChanges { namespace_gid: String },
    NoteableNotes { project_id: u64, noteable_type: &'static str, noteable_id: u64 },
}

impl RealtimeTopic {
    pub fn capability(&self) -> CapabilityKind {
        match self {
            Self::CiPipelineStatuses { .. } => CapabilityKind::CiPipelineStatuses,
            Self::CiPipelineStatus { .. } => CapabilityKind::CiPipelineStatus,
            Self::CiJobStatus { .. } => CapabilityKind::CiJobStatus,
            Self::CiStageUpdated { .. } => CapabilityKind::CiStageUpdated,
            Self::CiStageStatus { .. } => CapabilityKind::CiStageStatus,
            Self::CiPipelineScheduleStatus { .. } => CapabilityKind::CiPipelineScheduleStatus,
            Self::CiPipelineCreationRequests { .. } => CapabilityKind::CiPipelineCreationRequests,
            Self::MrMergeStatus { .. } => CapabilityKind::MrMergeStatus,
            Self::MrApprovalState { .. } => CapabilityKind::MrApprovalState,
            Self::MrReviewers { .. } => CapabilityKind::MrReviewers,
            Self::MrDiffGenerated { .. } => CapabilityKind::MrDiffGenerated,
            Self::IssuableTitle { .. } => CapabilityKind::IssuableTitle,
            Self::IssuableDescription { .. } => CapabilityKind::IssuableDescription,
            Self::IssuableAssignees { .. } => CapabilityKind::IssuableAssignees,
            Self::IssuableLabels { .. } => CapabilityKind::IssuableLabels,
            Self::IssuableMilestone { .. } => CapabilityKind::IssuableMilestone,
            Self::IssuableTodo { .. } => CapabilityKind::IssuableTodo,
            Self::UserMergeRequest { .. } => CapabilityKind::UserMergeRequest,
            Self::WorkItemUpdated { .. } => CapabilityKind::WorkItemUpdated,
            Self::NamespaceWorkItemChanges { .. } => CapabilityKind::NamespaceWorkItemChanges,
            Self::NoteableNotes { .. } => CapabilityKind::NoteableNotes,
        }
    }

    pub fn identifier_value(&self, nonce: &str) -> Value {
        match self {
            Self::CiPipelineStatuses { project_id } => gql_id(Q_CI_PIPELINE_STATUSES, json!({ "projectId": project_gid(*project_id) }), "ciPipelineStatusesUpdated", nonce),
            Self::CiPipelineStatus { pipeline_id } => gql_id(Q_CI_PIPELINE_STATUS, json!({ "pipelineId": pipeline_gid(*pipeline_id) }), "ciPipelineStatusUpdated", nonce),
            Self::CiJobStatus { job_id } => gql_id(Q_CI_JOB_STATUS, json!({ "jobId": job_gid(*job_id) }), "ciJobStatusUpdated", nonce),
            Self::CiStageUpdated { stage_id } => gql_id(Q_CI_STAGE_UPDATED, json!({ "stageId": stage_gid(*stage_id) }), "ciStageUpdated", nonce),
            Self::CiStageStatus { stage_id } => gql_id(Q_CI_STAGE_STATUS, json!({ "stageId": stage_gid(*stage_id) }), "ciStageStatusUpdated", nonce),
            Self::CiPipelineScheduleStatus { project_id } => gql_id(Q_CI_PIPELINE_SCHEDULE_STATUS, json!({ "projectId": project_gid(*project_id) }), "ciPipelineScheduleStatusUpdated", nonce),
            Self::CiPipelineCreationRequests { mr_id } => gql_id(Q_CI_PIPELINE_CREATION_REQUESTS, json!({ "mergeRequestId": merge_request_gid(*mr_id) }), "mrPipelineCreationRequestUpdated", nonce),
            Self::MrMergeStatus { mr_id } => gql_id(Q_MR_MERGE_STATUS, json!({ "issuableId": merge_request_gid(*mr_id) }), "mrMergeStatusUpdated", nonce),
            Self::MrApprovalState { mr_id } => gql_id(Q_MR_APPROVAL_STATE, json!({ "issuableId": merge_request_gid(*mr_id) }), "mrApprovalStateUpdated", nonce),
            Self::MrReviewers { mr_id } => gql_id(Q_MR_REVIEWERS, json!({ "issuableId": merge_request_gid(*mr_id) }), "mrReviewersUpdated", nonce),
            Self::MrDiffGenerated { mr_id } => gql_id(Q_MR_DIFF_GENERATED, json!({ "issuableId": merge_request_gid(*mr_id) }), "mrDiffGenerated", nonce),
            Self::IssuableTitle { issuable_type, issuable_id } => gql_id(Q_ISSUABLE_TITLE, json!({ "issuableId": issuable_gid(issuable_type, *issuable_id) }), "issuableTitleUpdated", nonce),
            Self::IssuableDescription { issuable_type, issuable_id } => gql_id(Q_ISSUABLE_DESCRIPTION, json!({ "issuableId": issuable_gid(issuable_type, *issuable_id) }), "issuableDescriptionUpdated", nonce),
            Self::IssuableAssignees { issuable_type, issuable_id } => gql_id(Q_ISSUABLE_ASSIGNEES, json!({ "issuableId": issuable_gid(issuable_type, *issuable_id) }), "issuableAssigneesUpdated", nonce),
            Self::IssuableLabels { issuable_type, issuable_id } => gql_id(Q_ISSUABLE_LABELS, json!({ "issuableId": issuable_gid(issuable_type, *issuable_id) }), "issuableLabelsUpdated", nonce),
            Self::IssuableMilestone { issuable_type, issuable_id } => gql_id(Q_ISSUABLE_MILESTONE, json!({ "issuableId": issuable_gid(issuable_type, *issuable_id) }), "issuableMilestoneUpdated", nonce),
            Self::IssuableTodo { issuable_type, issuable_id } => gql_id(Q_ISSUABLE_TODO, json!({ "issuableId": issuable_gid(issuable_type, *issuable_id) }), "issuableTodoUpdated", nonce),
            Self::UserMergeRequest { user_id } => gql_id(Q_USER_MERGE_REQUEST, json!({ "userId": user_gid(*user_id) }), "userMergeRequestUpdated", nonce),
            Self::WorkItemUpdated { work_item_id } => gql_id(Q_WORK_ITEM_UPDATED, json!({ "workItemId": work_item_gid(*work_item_id) }), "workItemUpdated", nonce),
            Self::NamespaceWorkItemChanges { namespace_gid } => gql_id(Q_NAMESPACE_WORK_ITEM_CHANGES, json!({ "namespaceId": namespace_gid }), "namespaceWorkItemChanges", nonce),
            Self::NoteableNotes { project_id, noteable_type, noteable_id } => json!({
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
