use serde_json::{json, Value};

use super::events::RealtimeEvent;
use super::protocol_parse::parse_graphql_data;
use super::topics::RealtimeTopic;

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

pub fn parse_topic_message(
    host_epoch: u64,
    topic: &RealtimeTopic,
    payload: &Value,
) -> ParsedTopicMessage {
    if let RealtimeTopic::NoteableNotes { project_id, noteable_id, .. } = topic {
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

    parse_graphql_data(host_epoch, topic, data)
        .map_or(ParsedTopicMessage::Ignore, ParsedTopicMessage::Event)
}
