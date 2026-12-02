use serde_json::{json, Value};

use super::events::RealtimeEvent;
use super::topics::{parse_gid_numeric_id, RealtimeTopic};

#[derive(Debug, Clone, PartialEq)]
pub enum ActionCableFrame {
    Welcome,
    Ping,
    ConfirmSubscription { identifier: String },
    RejectSubscription { identifier: String },
    Disconnect { reconnect: bool, reason: Option<String> },
    Message { identifier: String, payload: Value },
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ParsedTopicMessage {
    Event(RealtimeEvent),
    SchemaError(String),
    OtherError(String),
    Ignore,
}

pub fn encode_subscribe(identifier: &str) -> String {
    json!({ "command": "subscribe", "identifier": identifier }).to_string()
}

pub fn encode_unsubscribe(identifier: &str) -> String {
    json!({ "command": "unsubscribe", "identifier": identifier }).to_string()
}

pub fn decode_frame(raw: &str) -> Option<ActionCableFrame> {
    let value: Value = serde_json::from_str(raw).ok()?;
    let obj = value.as_object()?;
    if let Some(kind) = obj.get("type").and_then(Value::as_str) {
        return Some(match kind {
            "welcome" => ActionCableFrame::Welcome,
            "ping" => ActionCableFrame::Ping,
            "confirm_subscription" => ActionCableFrame::ConfirmSubscription {
                identifier: obj.get("identifier").and_then(Value::as_str)?.to_owned(),
            },
            "reject_subscription" => ActionCableFrame::RejectSubscription {
                identifier: obj.get("identifier").and_then(Value::as_str)?.to_owned(),
            },
            "disconnect" => ActionCableFrame::Disconnect {
                reconnect: obj.get("reconnect").and_then(Value::as_bool).unwrap_or(true),
                reason: obj.get("reason").and_then(Value::as_str).map(str::to_owned),
            },
            _ => ActionCableFrame::Unknown,
        });
    }
    let identifier = obj.get("identifier").and_then(Value::as_str)?.to_owned();
    let payload = obj.get("message").cloned().unwrap_or(Value::Null);
    Some(ActionCableFrame::Message { identifier, payload })
}

pub fn normalize_gql_status(raw: &str) -> Option<String> {
    let canonical = match raw.trim().to_ascii_lowercase().as_str() {
        "created" => "created",
        "waiting_for_resource" => "waiting_for_resource",
        "preparing" => "preparing",
        "waiting_for_callback" => "waiting_for_callback",
        "pending" => "pending",
        "running" => "running",
        "success" | "passed" => "success",
        "failed" => "failed",
        "canceling" | "cancelling" => "canceling",
        "canceled" | "cancelled" => "canceled",
        "skipped" => "skipped",
        "manual" => "manual",
        "scheduled" => "scheduled",
        _ => return None,
    };
    Some(canonical.to_owned())
}

pub fn is_schema_unknown_error(message: &str) -> bool {
    let m = message.to_ascii_lowercase();
    let missing = m.contains("doesn't exist")
        || m.contains("does not exist")
        || m.contains("unknown argument")
        || m.contains("unknown type")
        || m.contains("cannot query field");
    let schema = m.contains("field ")
        || m.contains("argument ")
        || m.contains("type ")
        || m.contains("subscription");
    missing && schema
}

fn extract_errors(payload: &Value) -> Vec<String> {
    payload
        .get("result")
        .and_then(|r| r.get("errors"))
        .or_else(|| payload.get("errors"))
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|e| e.get("message").and_then(Value::as_str).map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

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

fn mr_event(data: &Value, field: &str, event: RealtimeEvent) -> Option<RealtimeEvent> {
    data.get(field).filter(|v| !v.is_null()).map(|_| event)
}

pub fn parse_topic_message(
    host_epoch: u64,
    topic: &RealtimeTopic,
    payload: &Value,
) -> ParsedTopicMessage {
    if let RealtimeTopic::NoteableNotes {
        project_id,
        noteable_id,
        ..
    } = topic
    {
        return if payload.is_null() {
            ParsedTopicMessage::Ignore
        } else {
            ParsedTopicMessage::Event(RealtimeEvent::NoteableNotesUpdated {
                host_epoch,
                project_id: *project_id,
                noteable_id: *noteable_id,
            })
        };
    }

    let errors = extract_errors(payload);
    if !errors.is_empty() {
        let joined = errors.join("; ");
        return if errors.iter().any(|e| is_schema_unknown_error(e)) {
            ParsedTopicMessage::SchemaError(joined)
        } else {
            ParsedTopicMessage::OtherError(joined)
        };
    }

    let Some(data) = payload.get("result").and_then(|r| r.get("data")) else {
        return ParsedTopicMessage::Ignore;
    };

    let event = match topic {
        RealtimeTopic::CiPipelineStatuses { project_id } => {
            parse_ci_node(data, "ciPipelineStatusesUpdated", None).map(|(pipeline_id, status)| {
                RealtimeEvent::PipelineUpdated { host_epoch, project_id: Some(*project_id), pipeline_id, status }
            })
        }
        RealtimeTopic::CiPipelineStatus { pipeline_id } => {
            parse_ci_node(data, "ciPipelineStatusUpdated", Some(*pipeline_id)).map(|(id, status)| {
                RealtimeEvent::PipelineUpdated { host_epoch, project_id: None, pipeline_id: id, status }
            })
        }
        RealtimeTopic::CiJobStatus { job_id } => {
            parse_ci_node(data, "ciJobStatusUpdated", Some(*job_id))
                .map(|(id, status)| RealtimeEvent::JobStatusUpdated { host_epoch, job_id: id, status })
        }
        RealtimeTopic::MrMergeStatus { mr_id } => mr_event(data, "mergeRequestMergeStatusUpdated", RealtimeEvent::MrMergeStatusUpdated { host_epoch, mr_id: *mr_id }),
        RealtimeTopic::MrApprovalState { mr_id } => mr_event(data, "mergeRequestApprovalStateUpdated", RealtimeEvent::MrApprovalStateUpdated { host_epoch, mr_id: *mr_id }),
        RealtimeTopic::MrReviewers { mr_id } => mr_event(data, "mergeRequestReviewersUpdated", RealtimeEvent::MrReviewersUpdated { host_epoch, mr_id: *mr_id }),
        RealtimeTopic::MrDiffGenerated { mr_id } => mr_event(data, "mergeRequestDiffGenerated", RealtimeEvent::MrDiffGenerated { host_epoch, mr_id: *mr_id }),
        RealtimeTopic::NoteableNotes { .. } => unreachable!(),
    };
    event.map_or(ParsedTopicMessage::Ignore, ParsedTopicMessage::Event)
}
