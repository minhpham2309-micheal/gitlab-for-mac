use serde_json::Value;

use super::events::{IssuableFieldKind, RealtimeEvent};
use super::protocol::normalize_gql_status;
use super::topics::{parse_gid_numeric_id, RealtimeTopic};

fn parse_ci_node(data: &Value, field: &str, fallback_id: Option<u64>) -> Option<(u64, String)> {
    let node = data.get(field).filter(|v| !v.is_null())?;
    let id = node
        .get("id")
        .and_then(Value::as_str)
        .and_then(parse_gid_numeric_id)
        .or(fallback_id)?;
    let status = node
        .get("status")
        .and_then(Value::as_str)
        .and_then(normalize_gql_status)?;
    Some((id, status))
}

fn non_null_event(data: &Value, field: &str, event: RealtimeEvent) -> Option<RealtimeEvent> {
    data.get(field).filter(|v| !v.is_null()).map(|_| event)
}

fn parse_gid_field(node: &Value, key: &str) -> Option<u64> {
    node.get(key).and_then(Value::as_str).and_then(parse_gid_numeric_id)
}

fn parse_pipeline_creation(host_epoch: u64, mr_id: u64, data: &Value) -> Option<RealtimeEvent> {
    let node = data.get("ciPipelineCreationRequestsUpdated").filter(|v| !v.is_null())?;
    let reqs = node.get("pipelineCreationRequests").and_then(Value::as_array);
    let creating = reqs.is_some_and(|list| {
        list.iter().any(|r| {
            r.get("status")
                .and_then(Value::as_str)
                .is_some_and(|s| s.eq_ignore_ascii_case("IN_PROGRESS"))
        })
    });
    let pipeline_id = reqs.and_then(|list| {
        list.iter().rev().find_map(|r| parse_gid_field(r, "pipelineId"))
    });
    Some(RealtimeEvent::MrPipelineCreationUpdated {
        host_epoch,
        mr_id,
        creating,
        pipeline_id,
    })
}

pub(super) fn parse_graphql_data(
    host_epoch: u64,
    topic: &RealtimeTopic,
    data: &Value,
) -> Option<RealtimeEvent> {
    match topic {
        RealtimeTopic::CiPipelineStatuses { project_id } => {
            parse_ci_node(data, "ciPipelineStatusesUpdated", None).map(|(pipeline_id, status)| {
                RealtimeEvent::PipelineUpdated {
                    host_epoch,
                    project_id: Some(*project_id),
                    pipeline_id,
                    status,
                }
            })
        }
        RealtimeTopic::CiPipelineStatus { pipeline_id } => {
            parse_ci_node(data, "ciPipelineStatusUpdated", Some(*pipeline_id)).map(|(id, status)| {
                RealtimeEvent::PipelineUpdated {
                    host_epoch,
                    project_id: None,
                    pipeline_id: id,
                    status,
                }
            })
        }
        RealtimeTopic::CiJobStatus { job_id } => {
            parse_ci_node(data, "ciJobStatusUpdated", Some(*job_id)).map(|(id, status)| {
                RealtimeEvent::JobStatusUpdated { host_epoch, job_id: id, status }
            })
        }
        RealtimeTopic::CiStageUpdated { stage_id } => {
            non_null_event(
                data,
                "ciStageUpdated",
                RealtimeEvent::CiStageUpdated { host_epoch, stage_id: *stage_id, status: None },
            )
        }
        RealtimeTopic::CiStageStatus { stage_id } => {
            let node = data.get("ciStageStatusUpdated").filter(|v| !v.is_null())?;
            let status = node.get("status").and_then(Value::as_str).and_then(normalize_gql_status);
            Some(RealtimeEvent::CiStageUpdated { host_epoch, stage_id: *stage_id, status })
        }
        RealtimeTopic::CiPipelineScheduleStatus { project_id } => {
            let node = data.get("ciPipelineScheduleStatusUpdated").filter(|v| !v.is_null())?;
            Some(RealtimeEvent::PipelineScheduleUpdated {
                host_epoch,
                project_id: *project_id,
                schedule_id: parse_gid_field(node, "id"),
            })
        }
        RealtimeTopic::CiPipelineCreationRequests { mr_id } => {
            parse_pipeline_creation(host_epoch, *mr_id, data)
        }
        RealtimeTopic::MrMergeStatus { mr_id } => non_null_event(
            data, "mergeRequestMergeStatusUpdated",
            RealtimeEvent::MrMergeStatusUpdated { host_epoch, mr_id: *mr_id },
        ),
        RealtimeTopic::MrApprovalState { mr_id } => non_null_event(
            data, "mergeRequestApprovalStateUpdated",
            RealtimeEvent::MrApprovalStateUpdated { host_epoch, mr_id: *mr_id },
        ),
        RealtimeTopic::MrReviewers { mr_id } => non_null_event(
            data, "mergeRequestReviewersUpdated",
            RealtimeEvent::MrReviewersUpdated { host_epoch, mr_id: *mr_id },
        ),
        RealtimeTopic::MrDiffGenerated { mr_id } => non_null_event(
            data, "mergeRequestDiffGenerated",
            RealtimeEvent::MrDiffGenerated { host_epoch, mr_id: *mr_id },
        ),
        RealtimeTopic::IssuableTitle { issuable_id, .. } => non_null_event(
            data, "issuableTitleUpdated",
            RealtimeEvent::IssuableMetadataUpdated { host_epoch, issuable_id: *issuable_id, field: IssuableFieldKind::Title },
        ),
        RealtimeTopic::IssuableDescription { issuable_id, .. } => non_null_event(
            data, "issuableDescriptionUpdated",
            RealtimeEvent::IssuableMetadataUpdated { host_epoch, issuable_id: *issuable_id, field: IssuableFieldKind::Description },
        ),
        RealtimeTopic::IssuableAssignees { issuable_id, .. } => non_null_event(
            data, "issuableAssigneesUpdated",
            RealtimeEvent::IssuableMetadataUpdated { host_epoch, issuable_id: *issuable_id, field: IssuableFieldKind::Assignees },
        ),
        RealtimeTopic::IssuableLabels { issuable_id, .. } => non_null_event(
            data, "issuableLabelsUpdated",
            RealtimeEvent::IssuableMetadataUpdated { host_epoch, issuable_id: *issuable_id, field: IssuableFieldKind::Labels },
        ),
        RealtimeTopic::IssuableMilestone { issuable_id, .. } => non_null_event(
            data, "issuableMilestoneUpdated",
            RealtimeEvent::IssuableMetadataUpdated { host_epoch, issuable_id: *issuable_id, field: IssuableFieldKind::Milestone },
        ),
        RealtimeTopic::IssuableTodo { issuable_id, .. } => non_null_event(
            data, "issuableTodoUpdated",
            RealtimeEvent::IssuableTodoUpdated { host_epoch, issuable_id: *issuable_id },
        ),
        RealtimeTopic::UserMergeRequest { user_id } => {
            let node = data.get("userMergeRequestUpdated").filter(|v| !v.is_null())?;
            Some(RealtimeEvent::UserMergeRequestUpdated {
                host_epoch,
                user_id: *user_id,
                mr_id: parse_gid_field(node, "id"),
            })
        }
        RealtimeTopic::WorkItemUpdated { work_item_id } => non_null_event(
            data, "workItemUpdated",
            RealtimeEvent::WorkItemUpdated { host_epoch, work_item_id: *work_item_id },
        ),
        RealtimeTopic::NamespaceWorkItemChanges { namespace_gid } => {
            let node = data.get("namespaceWorkItemChanges").filter(|v| !v.is_null())?;
            Some(RealtimeEvent::NamespaceWorkItemChanged {
                host_epoch,
                namespace_gid: namespace_gid.clone(),
                work_item_id: parse_gid_field(node, "workItemId"),
            })
        }
        RealtimeTopic::NoteableNotes { .. } => unreachable!(),
    }
}
