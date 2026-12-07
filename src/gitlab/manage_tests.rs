use std::collections::HashMap;

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::config::HostAuth;

use super::api_activity::{build_events_path, merge_team_events};
use super::api_labels::is_label_already_exists_error;
use super::api_members::{build_shareable_groups_path, build_update_member_payload};
use super::api_members_graphql::parse_graphql_members_page;
use super::api_members_merge::{merge_member_entry, merge_rest_members, should_fallback_to_rest, RestMember};
use super::client::GitLab;
use super::error::GitLabError;
use super::types_activity::{ActivityFilterTab, ProjectEvent};
use super::types_labels::{
    ProjectLabel, UpdateLabelInput, DEFAULT_GITLAB_LABELS, LABEL_COLOR_PRESETS,
};
use super::types_members::{MemberOrigin, ProjectMember};
use super::types_project::ProjectDetail;

#[test]
fn activity_deserialization_filter_params_and_team_merge() {
    let raw = r#"[
        {"id":10,"action_name":"pushed to","created_at":"2026-12-01T10:00:00Z","push_data":{"commit_count":2,"action":"pushed","ref_type":"branch","ref":"main","commit_from":"11111111","commit_to":"22222222","commit_title":"Fix bug"}},
        {"id":11,"action_name":"pushed new","created_at":"2026-12-01T09:00:00Z","push_data":{"commit_count":1,"action":"created","ref_type":"tag","ref":"v1.2.0"}},
        {"id":12,"action_name":"deleted","created_at":"2026-12-01T08:00:00Z","push_data":{"commit_count":0,"action":"removed","ref_type":"branch","ref":"old-feat"}},
        {"id":13,"action_name":"accepted","target_type":"MergeRequest","target_iid":42,"target_title":"Add Manage","created_at":"2026-12-01T07:00:00Z"},
        {"id":14,"action_name":"opened","target_type":"Issue","target_iid":7,"target_title":"Track activity","created_at":"2026-12-01T06:00:00Z"},
        {"id":15,"action_name":"commented on","target_type":"DiffNote","target_title":"Add Manage","created_at":"2026-12-01T05:00:00Z","note":{"body":"Looks good","noteable_type":"MergeRequest","noteable_iid":42}},
        {"id":16,"action_name":"joined","created_at":"2026-12-01T04:00:00Z"},
        {"id":17,"action_name":"left","created_at":"2026-12-01T04:30:00Z"},
        {"id":18,"action_name":"expired","created_at":"2026-12-01T05:30:00Z"}
    ]"#;
    let events: Vec<ProjectEvent> = serde_json::from_str(raw).unwrap();
    assert_eq!(events.len(), 9);
    assert_eq!(events[0].push_data.as_ref().unwrap().commit_count, 2);
    assert_eq!(events[1].push_data.as_ref().unwrap().ref_type.as_deref(), Some("tag"));
    assert_eq!(events[2].push_data.as_ref().unwrap().action.as_deref(), Some("removed"));
    assert_eq!(events[3].target_iid, Some(42));
    assert_eq!(events[4].target_type.as_deref(), Some("Issue"));
    assert_eq!(events[5].note.as_ref().unwrap().noteable_iid, Some(42));

    assert_eq!(ActivityFilterTab::All.query_param(), None);
    assert_eq!(ActivityFilterTab::Push.query_param(), Some(("action", "pushed")));
    assert_eq!(ActivityFilterTab::Merge.query_param(), Some(("target_type", "merge_request")));
    assert_eq!(ActivityFilterTab::Issue.query_param(), Some(("target_type", "issue")));
    assert_eq!(ActivityFilterTab::Comments.query_param(), Some(("action", "commented")));
    assert_eq!(ActivityFilterTab::Wiki.query_param(), Some(("target_type", "wiki")));
    assert_eq!(ActivityFilterTab::Designs.query_param(), Some(("target_type", "design")));
    assert_eq!(ActivityFilterTab::Team.query_param(), None);
    assert!(build_events_path(9, Some(("action", "pushed")), 0, 250).contains("per_page=100&page=1&action=pushed"));

    let merged = merge_team_events(
        vec![events[6].clone(), events[7].clone()],
        vec![events[7].clone()],
        vec![events[8].clone()],
    );
    let ids: Vec<u64> = merged.iter().map(|e| e.id).collect();
    assert_eq!(ids, vec![18, 17, 16]);
}

#[test]
fn members_graphql_parsing_dedup_rest_fallback_and_payloads() {
    let gql = json!({
        "data": {
            "project": {
                "id": "gid://gitlab/Project/10",
                "group": { "name": "backend", "fullPath": "acme/backend" },
                "projectMembers": {
                    "pageInfo": { "hasNextPage": true, "endCursor": "cursor-2" },
                    "nodes": [
                        {
                            "id": "gid://gitlab/ProjectMember/1",
                            "accessLevel": { "integerValue": 30 },
                            "createdAt": "2026-01-10T00:00:00Z",
                            "expiresAt": "2027-01-01",
                            "createdBy": { "username": "lead" },
                            "project": { "id": "gid://gitlab/Project/10", "fullPath": "acme/backend/demo" },
                            "user": { "id": "gid://gitlab/User/101", "username": "alice", "name": "Alice", "state": "active", "bot": false, "createdAt": "2024-01-01T00:00:00Z", "lastActivityOn": "2026-12-01", "status": { "emoji": "rocket", "message": "Shipping" } }
                        },
                        {
                            "id": "gid://gitlab/GroupMember/2",
                            "accessLevel": { "integerValue": 40 },
                            "expiresAt": "2028-01-01",
                            "project": { "id": "gid://gitlab/Project/10", "fullPath": "acme/backend/demo" },
                            "user": { "id": "gid://gitlab/User/101", "username": "alice", "name": "Alice", "state": "active", "bot": false }
                        },
                        {
                            "id": "gid://gitlab/GroupMember/3",
                            "accessLevel": { "integerValue": 20 },
                            "user": { "id": "gid://gitlab/User/102", "username": "bob", "name": "Bob", "state": "blocked", "bot": false }
                        }
                    ]
                }
            }
        }
    });
    let (nodes, next) = parse_graphql_members_page(gql.to_string().as_bytes(), "acme/backend/demo").unwrap();
    assert_eq!(next.as_deref(), Some("cursor-2"));
    assert_eq!(nodes.len(), 3);
    assert_eq!(nodes[0].status_emoji.as_deref(), Some("rocket"));
    assert_eq!(nodes[0].created_by.as_deref(), Some("lead"));
    assert_eq!(nodes[0].last_activity_on.as_deref(), Some("2026-12-01"));
    // GroupMember with colliding project.id is never misclassified as direct!
    assert!(!nodes[1].is_direct);
    assert_eq!(nodes[2].state, "blocked");
    assert!(matches!(nodes[2].origin, MemberOrigin::Inherited { ref group_full_path, .. } if group_full_path == "acme/backend"));

    // Dedup by user.id preserves direct_access_level & direct expires_at (no inherited expiration leak).
    let mut by_id: HashMap<u64, ProjectMember> = HashMap::new();
    let mut direct_no_exp = nodes[0].clone();
    direct_no_exp.expires_at = None;
    merge_member_entry(&mut by_id, nodes[1].clone());
    merge_member_entry(&mut by_id, direct_no_exp);
    let alice = by_id.get(&101).unwrap();
    assert!(alice.is_direct && alice.direct_access_level == Some(30) && alice.effective_access_level == 40);
    assert_eq!(alice.expires_at, None);

    // REST overlay fallback combines /members/all + /members direct entries.
    let all: Vec<RestMember> = serde_json::from_str(r#"[{"id":101,"username":"alice","name":"Alice","access_level":40},{"id":103,"username":"carol","name":"Carol","access_level":20}]"#).unwrap();
    let direct: Vec<RestMember> = serde_json::from_str(r#"[{"id":101,"username":"alice","name":"Alice","access_level":30,"expires_at":"2027-02-01"}]"#).unwrap();
    let merged = merge_rest_members(all, direct, "acme/backend/demo");
    let m_alice = merged.iter().find(|m| m.id == 101).unwrap();
    let m_carol = merged.iter().find(|m| m.id == 103).unwrap();
    assert!(m_alice.is_direct && m_alice.direct_access_level == Some(30) && m_alice.effective_access_level == 40);
    assert!(!m_carol.is_direct && matches!(m_carol.origin, MemberOrigin::Inherited { ref group_full_path, .. } if group_full_path == "acme/backend"));

    // Fallback policy: ONLY 404/405/501 fallback; auth/rate-limit errors never masked.
    for s in [404, 405, 501] { assert!(should_fallback_to_rest(&GitLabError::Http { status: s, body: String::new() })); }
    for s in [401, 403, 429, 500] { assert!(!should_fallback_to_rest(&GitLabError::Http { status: s, body: String::new() })); }

    // ProjectDetail.shared_with_groups + member payloads + shareable groups query.
    let detail: ProjectDetail = serde_json::from_str(r#"{"id":10,"shared_with_groups":[{"group_id":8,"group_name":"QA","group_full_path":"acme/qa","group_access_level":30,"expires_at":"2027-06-01"}]}"#).unwrap();
    assert_eq!(detail.shared_with_groups.len(), 1);
    assert_eq!(detail.shared_with_groups[0].group_full_path, "acme/qa");

    let clear_payload = build_update_member_payload(40, Some(None));
    assert_eq!(clear_payload["access_level"], 40);
    assert!(clear_payload.get("expires_at").unwrap().is_null());
    let set_payload = build_update_member_payload(30, Some(Some("2027-05-01")));
    assert_eq!(set_payload["expires_at"], "2027-05-01");
    let groups_path = build_shareable_groups_path("platform");
    assert!(groups_path.contains("min_access_level=10"));
    assert!(!groups_path.contains("all_available") && !groups_path.contains("top_level_only"));
}

#[test]
fn labels_legacy_deserialization_priority_null_presets_and_409_handling() {
    let legacy: ProjectLabel = serde_json::from_str(r##"{"id":1,"name":"bug","color":"#cc338b","is_project_label":true}"##).unwrap();
    assert!(!legacy.archived);
    let modern: ProjectLabel = serde_json::from_str(r##"{"id":2,"name":"old","color":"#6699cc","archived":true,"priority":1,"is_project_label":true}"##).unwrap();
    assert!(modern.archived && modern.priority == Some(1));

    let unprioritize = serde_json::to_value(UpdateLabelInput { priority: Some(None), ..Default::default() }).unwrap();
    assert!(unprioritize.get("priority").is_some_and(|v| v.is_null()));
    let untouched = serde_json::to_value(UpdateLabelInput { color: Some("#1f75cb".into()), ..Default::default() }).unwrap();
    assert!(untouched.get("priority").is_none());

    assert_eq!(LABEL_COLOR_PRESETS.len(), 14);
    assert_eq!(DEFAULT_GITLAB_LABELS.len(), 8);
    assert!(is_label_already_exists_error(&GitLabError::Http { status: 409, body: String::new() }));
    assert!(is_label_already_exists_error(&GitLabError::Http { status: 400, body: "Label already exists".into() }));
    assert!(!is_label_already_exists_error(&GitLabError::Http { status: 403, body: "Forbidden".into() }));
}

#[test]
fn send_paginated_redacts_active_token_in_http_error() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let token = "aaaaaaaaaaaa-test-token";
    let err_msg = rt.block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let srv = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 2048];
            let _ = sock.read(&mut buf).await;
            let body = format!(r#"{{"message":"invalid token {token}"}}"#);
            let resp = format!("HTTP/1.1 401 Unauthorized\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            let _ = sock.write_all(resp.as_bytes()).await;
        });
        let client = GitLab::new(HostAuth {
            hostname: format!("127.0.0.1:{}", addr.port()),
            api_host: format!("127.0.0.1:{}", addr.port()),
            api_protocol: "http".into(),
            token: token.into(),
            user: Some("tester".into()),
        }).unwrap();
        let err = client.project_labels(1, false).await.unwrap_err();
        let _ = srv.await;
        format!("{err} | {}", err.api_message())
    });
    assert!(err_msg.contains("[REDACTED]"), "expected redacted error, got: {err_msg}");
    assert!(!err_msg.contains(token), "active token leaked in error: {err_msg}");
}
