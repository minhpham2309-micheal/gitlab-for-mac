use serde_json::{json, Value};

pub(super) const Q_CI_PIPELINE_STATUSES: &str =
    "subscription ciPipelineStatusesUpdated($projectId: ProjectID) { ciPipelineStatusesUpdated(projectId: $projectId) { id status } }";
pub(super) const Q_CI_PIPELINE_STATUS: &str =
    "subscription ciPipelineStatusUpdated($pipelineId: CiPipelineID!) { ciPipelineStatusUpdated(pipelineId: $pipelineId) { id status } }";
pub(super) const Q_CI_JOB_STATUS: &str =
    "subscription ciJobStatusUpdated($jobId: CiBuildID!) { ciJobStatusUpdated(jobId: $jobId) { id status } }";
pub(super) const Q_CI_STAGE_UPDATED: &str =
    "subscription ciStageUpdated($stageId: CiStageID!) { ciStageUpdated(stageId: $stageId) { id status } }";
pub(super) const Q_CI_STAGE_STATUS: &str =
    "subscription ciStageStatusUpdated($stageId: CiStageID!) { ciStageStatusUpdated(stageId: $stageId) { id status } }";
pub(super) const Q_CI_PIPELINE_SCHEDULE_STATUS: &str =
    "subscription ciPipelineScheduleStatusUpdated($projectId: ProjectID!) { ciPipelineScheduleStatusUpdated(projectId: $projectId) { id } }";
pub(super) const Q_CI_PIPELINE_CREATION_REQUESTS: &str =
    "subscription mrPipelineCreationRequestUpdated($mergeRequestId: MergeRequestID!) { ciPipelineCreationRequestsUpdated(mergeRequestId: $mergeRequestId) { id pipelineCreationRequests { id status pipelineId } } }";

pub(super) const Q_MR_MERGE_STATUS: &str =
    "subscription mrMergeStatusUpdated($issuableId: IssuableID!) { mergeRequestMergeStatusUpdated(issuableId: $issuableId) { ... on MergeRequest { id } } }";
pub(super) const Q_MR_APPROVAL_STATE: &str =
    "subscription mrApprovalStateUpdated($issuableId: IssuableID!) { mergeRequestApprovalStateUpdated(issuableId: $issuableId) { ... on MergeRequest { id } } }";
pub(super) const Q_MR_REVIEWERS: &str =
    "subscription mrReviewersUpdated($issuableId: IssuableID!) { mergeRequestReviewersUpdated(issuableId: $issuableId) { ... on MergeRequest { id } } }";
pub(super) const Q_MR_DIFF_GENERATED: &str =
    "subscription mrDiffGenerated($issuableId: IssuableID!) { mergeRequestDiffGenerated(issuableId: $issuableId) { ... on MergeRequest { id } } }";

pub(super) const Q_ISSUABLE_TITLE: &str =
    "subscription issuableTitleUpdated($issuableId: IssuableID!) { issuableTitleUpdated(issuableId: $issuableId) { ... on MergeRequest { id } ... on Issue { id } } }";
pub(super) const Q_ISSUABLE_DESCRIPTION: &str =
    "subscription issuableDescriptionUpdated($issuableId: IssuableID!) { issuableDescriptionUpdated(issuableId: $issuableId) { ... on MergeRequest { id } ... on Issue { id } } }";
pub(super) const Q_ISSUABLE_ASSIGNEES: &str =
    "subscription issuableAssigneesUpdated($issuableId: IssuableID!) { issuableAssigneesUpdated(issuableId: $issuableId) { ... on MergeRequest { id } ... on Issue { id } } }";
pub(super) const Q_ISSUABLE_LABELS: &str =
    "subscription issuableLabelsUpdated($issuableId: IssuableID!) { issuableLabelsUpdated(issuableId: $issuableId) { ... on MergeRequest { id } ... on Issue { id } } }";
pub(super) const Q_ISSUABLE_MILESTONE: &str =
    "subscription issuableMilestoneUpdated($issuableId: IssuableID!) { issuableMilestoneUpdated(issuableId: $issuableId) { ... on MergeRequest { id } ... on Issue { id } } }";
pub(super) const Q_ISSUABLE_TODO: &str =
    "subscription issuableTodoUpdated($issuableId: IssuableID!) { issuableTodoUpdated(issuableId: $issuableId) { ... on MergeRequest { id } ... on Issue { id } } }";

pub(super) const Q_USER_MERGE_REQUEST: &str =
    "subscription userMergeRequestUpdated($userId: UserID!) { userMergeRequestUpdated(userId: $userId) { id } }";
pub(super) const Q_WORK_ITEM_UPDATED: &str =
    "subscription workItemUpdated($workItemId: WorkItemID!) { workItemUpdated(workItemId: $workItemId) { id } }";
pub(super) const Q_NAMESPACE_WORK_ITEM_CHANGES: &str =
    "subscription namespaceWorkItemChanges($namespaceId: NamespaceID!) { namespaceWorkItemChanges(namespaceId: $namespaceId) { workItemId action } }";

pub fn project_gid(project_id: u64) -> String {
    format!("gid://gitlab/Project/{project_id}")
}

pub fn pipeline_gid(pipeline_id: u64) -> String {
    format!("gid://gitlab/Ci::Pipeline/{pipeline_id}")
}

pub fn job_gid(job_id: u64) -> String {
    format!("gid://gitlab/Ci::Build/{job_id}")
}

pub fn stage_gid(stage_id: u64) -> String {
    format!("gid://gitlab/Ci::Stage/{stage_id}")
}

pub fn merge_request_gid(mr_id: u64) -> String {
    format!("gid://gitlab/MergeRequest/{mr_id}")
}

pub fn issue_gid(issue_id: u64) -> String {
    format!("gid://gitlab/Issue/{issue_id}")
}

pub fn issuable_gid(issuable_type: &str, issuable_id: u64) -> String {
    match issuable_type {
        "issue" => issue_gid(issuable_id),
        _ => merge_request_gid(issuable_id),
    }
}

pub fn work_item_gid(work_item_id: u64) -> String {
    format!("gid://gitlab/WorkItem/{work_item_id}")
}

pub fn user_gid(user_id: u64) -> String {
    format!("gid://gitlab/User/{user_id}")
}

pub fn parse_gid_numeric_id(gid: &str) -> Option<u64> {
    gid.rsplit('/').next()?.parse::<u64>().ok()
}

pub(super) fn gql_id(query: &str, variables: Value, operation_name: &str, nonce: &str) -> Value {
    json!({
        "channel": "GraphqlChannel",
        "query": query,
        "variables": variables,
        "operationName": operation_name,
        "nonce": nonce,
    })
}
