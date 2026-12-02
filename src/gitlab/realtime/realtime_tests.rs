use std::time::{Duration, Instant};

use serde_json::json;

use crate::gitlab::{job_is_live, pipeline_is_live};

use super::capabilities::CapabilityMatrix;
use super::events::RealtimeEvent;
use super::protocol::{
    decode_frame, encode_subscribe, encode_unsubscribe, is_schema_unknown_error,
    normalize_gql_status, parse_topic_message, ActionCableFrame, ParsedTopicMessage,
};
use super::topics::{CapabilityKind, RealtimeTopic};
use super::version::ServerVersion;

#[test]
fn action_cable_frames_and_graphql_enum_normalization() {
    let topic = RealtimeTopic::CiJobStatus { job_id: 42 };
    let id = topic.identifier_json("n1");
    assert!(id.contains("GraphqlChannel"));
    assert!(id.contains("gid://gitlab/Ci::Build/42"));
    assert!(encode_subscribe(&id).contains("\"command\":\"subscribe\""));
    assert!(encode_unsubscribe(&id).contains("\"command\":\"unsubscribe\""));

    assert_eq!(
        decode_frame(r#"{"type":"welcome"}"#),
        Some(ActionCableFrame::Welcome)
    );
    assert_eq!(
        decode_frame(r#"{"type":"disconnect","reconnect":false,"reason":"unauthorized"}"#),
        Some(ActionCableFrame::Disconnect {
            reconnect: false,
            reason: Some("unauthorized".into()),
        })
    );

    assert_eq!(normalize_gql_status("RUNNING").as_deref(), Some("running"));
    assert_eq!(
        normalize_gql_status("CANCELLING").as_deref(),
        Some("canceling")
    );
    assert_eq!(
        normalize_gql_status("WAITING_FOR_RESOURCE").as_deref(),
        Some("waiting_for_resource")
    );
    assert_eq!(normalize_gql_status("BOGUS_STATE"), None);

    let running_payload = json!({
        "result": { "data": { "ciJobStatusUpdated": { "id": "gid://gitlab/Ci::Build/42", "status": "RUNNING" } } }
    });
    match parse_topic_message(7, &topic, &running_payload) {
        ParsedTopicMessage::Event(RealtimeEvent::JobStatusUpdated {
            host_epoch,
            job_id,
            status,
        }) => {
            assert_eq!(host_epoch, 7);
            assert_eq!(job_id, 42);
            assert_eq!(status, "running");
            assert!(job_is_live(&status));
            assert!(pipeline_is_live(&status));
        }
        other => panic!("unexpected parsed message: {other:?}"),
    }
}

#[test]
fn distinguishes_schema_unknown_from_permission_errors() {
    let topic = RealtimeTopic::CiPipelineStatuses { project_id: 9 };
    let schema_err = json!({
        "result": { "errors": [{ "message": "Field 'ciPipelineStatusesUpdated' doesn't exist on type 'Subscription'" }] }
    });
    assert!(matches!(
        parse_topic_message(1, &topic, &schema_err),
        ParsedTopicMessage::SchemaError(_)
    ));
    assert!(is_schema_unknown_error(
        "Argument 'projectId' doesn't exist on Field 'ciPipelineStatusesUpdated'"
    ));

    let auth_err = json!({
        "result": { "errors": [{ "message": "The resource that you are attempting to access does not exist or you don't have permission" }] }
    });
    assert!(matches!(
        parse_topic_message(1, &topic, &auth_err),
        ParsedTopicMessage::OtherError(_)
    ));
}

#[test]
fn capability_matrix_handles_tiers_upgrade_rollback_500_and_proxy_recovery() {
    let t0 = Instant::now();
    let mut caps = CapabilityMatrix::new(Duration::from_secs(300));

    // < 16.7 skips WS entirely
    let v165 = ServerVersion::parse("16.5.0-ee".into(), "r1".into());
    assert!(caps.apply_server_version(Some(v165), t0, true));
    assert!(!caps.can_connect());

    // Upgrade 16.5 -> 18.6 unlocks Tier 1
    let v186 = ServerVersion::parse("18.6.0-ee".into(), "r2".into());
    assert!(caps.apply_server_version(Some(v186.clone()), t0, false));
    assert!(caps.can_connect());
    assert!(caps.is_supported(CapabilityKind::CiPipelineStatuses));
    assert!(caps.is_supported(CapabilityKind::CiPipelineStatus));

    // Rollback 18.6 -> 17.8 downgrades immediately (ignores anti-flap)
    let v178 = ServerVersion::parse("17.8.0-ee".into(), "r3".into());
    assert!(caps.apply_server_version(Some(v178), t0, false));
    assert!(caps.can_connect());
    assert!(!caps.is_supported(CapabilityKind::CiPipelineStatuses));
    assert!(!caps.is_supported(CapabilityKind::CiPipelineStatus));
    assert!(caps.is_supported(CapabilityKind::CiJobStatus));
    assert!(caps.is_supported(CapabilityKind::MrMergeStatus));
    assert!(caps.is_supported(CapabilityKind::NoteableNotes));

    // Upward flap within 5-min anti-flap window is suppressed; allowed after 5m
    assert!(!caps.apply_server_version(Some(v186.clone()), t0 + Duration::from_secs(60), false));
    assert!(caps.apply_server_version(Some(v186), t0 + Duration::from_secs(301), false));
    assert!(caps.is_supported(CapabilityKind::CiPipelineStatuses));

    // 3x 500 soft circuit-break (16.7-16.11)
    let t1 = t0 + Duration::from_secs(400);
    assert!(!caps.on_handshake_status(500, t1));
    assert!(!caps.on_handshake_status(500, t1));
    assert!(caps.on_handshake_status(500, t1));
    assert!(!caps.can_connect());
    assert!(caps.is_proxy_blocked());

    // Proxy recovery on same version (new == old) after anti-flap window
    assert!(!caps.clear_proxy_block_for_probe(t1 + Duration::from_secs(10), false));
    assert!(caps.clear_proxy_block_for_probe(t1 + Duration::from_secs(301), false));
    assert!(caps.can_connect());
}

#[test]
fn parses_all_extended_realtime_topics_and_version_gating() {
    use super::events::IssuableFieldKind;
    assert_eq!(CapabilityKind::ALL.len(), 21);

    let mut caps = CapabilityMatrix::new(Duration::ZERO);
    let t0 = Instant::now();
    caps.apply_server_version(Some(ServerVersion::parse("19.3.0-ee".into(), "r".into())), t0, true);
    for cap in CapabilityKind::ALL {
        assert!(caps.is_supported(cap), "expected {cap:?} supported on 19.3.0");
    }
    caps.apply_server_version(Some(ServerVersion::parse("18.7.0-ee".into(), "r".into())), t0, true);
    assert!(caps.is_supported(CapabilityKind::CiStageUpdated));
    assert!(!caps.is_supported(CapabilityKind::CiStageStatus));
    assert!(!caps.is_supported(CapabilityKind::NamespaceWorkItemChanges));

    let t_title = RealtimeTopic::IssuableTitle { issuable_type: "merge_request", issuable_id: 42 };
    assert!(t_title.identifier_json("n").contains("issuableTitleUpdated"));
    assert_eq!(
        parse_topic_message(1, &t_title, &json!({"result":{"data":{"issuableTitleUpdated":{"id":"gid://gitlab/MergeRequest/42"}}}})),
        ParsedTopicMessage::Event(RealtimeEvent::IssuableMetadataUpdated {
            host_epoch: 1, issuable_id: 42, field: IssuableFieldKind::Title
        })
    );

    let t_create = RealtimeTopic::CiPipelineCreationRequests { mr_id: 42 };
    assert_eq!(
        parse_topic_message(1, &t_create, &json!({
            "result":{"data":{"ciPipelineCreationRequestsUpdated":{
                "id":"gid://gitlab/MergeRequest/42",
                "pipelineCreationRequests":[{"id":"r1","status":"IN_PROGRESS","pipelineId":null}]
            }}}
        })),
        ParsedTopicMessage::Event(RealtimeEvent::MrPipelineCreationUpdated {
            host_epoch: 1, mr_id: 42, creating: true, pipeline_id: None
        })
    );
    assert_eq!(
        parse_topic_message(1, &t_create, &json!({
            "result":{"data":{"ciPipelineCreationRequestsUpdated":{
                "id":"gid://gitlab/MergeRequest/42",
                "pipelineCreationRequests":[{"id":"r1","status":"SUCCEEDED","pipelineId":"gid://gitlab/Ci::Pipeline/999"}]
            }}}
        })),
        ParsedTopicMessage::Event(RealtimeEvent::MrPipelineCreationUpdated {
            host_epoch: 1, mr_id: 42, creating: false, pipeline_id: Some(999)
        })
    );

    let t_ns = RealtimeTopic::NamespaceWorkItemChanges { namespace_gid: "gid://gitlab/Namespaces::ProjectNamespace/77".into() };
    assert_eq!(
        parse_topic_message(1, &t_ns, &json!({"result":{"data":{"namespaceWorkItemChanges":{"workItemId":"gid://gitlab/WorkItem/55","action":"CREATED"}}}})),
        ParsedTopicMessage::Event(RealtimeEvent::NamespaceWorkItemChanged {
            host_epoch: 1, namespace_gid: "gid://gitlab/Namespaces::ProjectNamespace/77".into(), work_item_id: Some(55)
        })
    );

    let t_stage = RealtimeTopic::CiStageStatus { stage_id: 301 };
    assert_eq!(
        parse_topic_message(1, &t_stage, &json!({"result":{"data":{"ciStageStatusUpdated":{"id":"gid://gitlab/Ci::Stage/301","status":"RUNNING"}}}})),
        ParsedTopicMessage::Event(RealtimeEvent::CiStageUpdated { host_epoch: 1, stage_id: 301, status: Some("running".into()) })
    );

    let t_user = RealtimeTopic::UserMergeRequest { user_id: 7 };
    assert_eq!(
        parse_topic_message(1, &t_user, &json!({"result":{"data":{"userMergeRequestUpdated":{"id":"gid://gitlab/MergeRequest/88"}}}})),
        ParsedTopicMessage::Event(RealtimeEvent::UserMergeRequestUpdated { host_epoch: 1, user_id: 7, mr_id: Some(88) })
    );
}
