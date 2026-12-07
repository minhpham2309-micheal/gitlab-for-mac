use std::collections::HashMap;

use serde::Deserialize;
use serde_json::json;

use super::api_members_merge::{
    finalize_members, merge_member_entry, merge_rest_members, parent_group_parts,
    should_fallback_to_rest, RestCreatedBy, RestMember,
};
use super::client::GitLab;
use super::error::{GitLabError, Result};
use super::realtime::queries::parse_gid_numeric_id;
use super::types_members::{MemberOrigin, MembersLoadResult, ProjectMember};

pub(crate) const MAX_MEMBER_PAGES: usize = 10;

const PROJECT_MEMBERS_QUERY: &str = r#"
query($projectPath: ID!, $after: String) {
  project(fullPath: $projectPath) {
    id
    group { name fullPath }
    projectMembers(relations: [DIRECT, INHERITED, INVITED_GROUPS], first: 100, after: $after) {
      pageInfo { hasNextPage endCursor }
      nodes {
        id
        accessLevel { integerValue }
        createdAt
        expiresAt
        createdBy { username }
        project { id fullPath }
        user {
          id username name avatarUrl state bot createdAt lastActivityOn
          status { emoji message }
        }
      }
    }
  }
}
"#;

#[derive(Deserialize)]
struct GqlResp { #[serde(default)] data: Option<GqlData>, #[serde(default)] errors: Vec<serde_json::Value> }
#[derive(Deserialize)]
struct GqlData { project: Option<GqlProject> }
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GqlProject {
    #[serde(default)] id: Option<String>,
    #[serde(default)] group: Option<GqlGroup>,
    project_members: Option<GqlMemberConn>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GqlMemberConn { #[serde(default)] page_info: GqlPageInfo, #[serde(default)] nodes: Vec<GqlMemberNode> }
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GqlPageInfo { #[serde(default)] has_next_page: bool, #[serde(default)] end_cursor: Option<String> }
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GqlMemberNode {
    #[serde(default)] id: String,
    #[serde(default)] access_level: Option<GqlAccessLevel>,
    #[serde(default)] created_at: Option<String>,
    #[serde(default)] expires_at: Option<String>,
    #[serde(default)] created_by: Option<RestCreatedBy>,
    #[serde(default)] project: Option<GqlRefProject>,
    #[serde(default)] user: Option<GqlUser>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GqlAccessLevel { #[serde(default)] integer_value: u32 }
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GqlRefProject { #[serde(default)] id: String, #[serde(default)] full_path: String }
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GqlGroup { #[serde(default)] name: String, #[serde(default)] full_path: String }
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GqlUser {
    id: String,
    #[serde(default)] username: String,
    #[serde(default)] name: String,
    #[serde(default)] avatar_url: Option<String>,
    #[serde(default)] state: String,
    #[serde(default)] bot: bool,
    #[serde(default)] created_at: Option<String>,
    #[serde(default)] last_activity_on: Option<String>,
    #[serde(default)] status: Option<GqlStatus>,
}
#[derive(Deserialize)]
struct GqlStatus { #[serde(default)] emoji: Option<String>, #[serde(default)] message: Option<String> }

pub(crate) fn parse_graphql_members_page(
    bytes: &[u8],
    full_path: &str,
) -> Option<(Vec<ProjectMember>, Option<String>)> {
    let parsed: GqlResp = serde_json::from_slice(bytes).ok()?;
    if !parsed.errors.is_empty() { return None; }
    let project = parsed.data?.project?;
    let conn = project.project_members?;
    let parent_group = project.group.or_else(|| {
        parent_group_parts(full_path).map(|(name, full_path)| GqlGroup { name, full_path })
    });
    let mut out = Vec::with_capacity(conn.nodes.len());
    for node in conn.nodes {
        let Some(user) = node.user else { continue; };
        let Some(uid) = parse_gid_numeric_id(&user.id) else { continue; };
        let level = node.access_level.map(|a| a.integer_value).unwrap_or(0);
        let is_direct = if node.id.contains("GroupMember") {
            false
        } else if node.id.contains("ProjectMember") {
            true
        } else {
            node.project.as_ref().is_some_and(|p| {
                (!p.full_path.is_empty() && p.full_path.eq_ignore_ascii_case(full_path))
                    || (!p.id.is_empty() && project.id.as_deref() == Some(p.id.as_str()))
            })
        };
        let origin = if is_direct {
            MemberOrigin::Direct
        } else if let Some(g) = parent_group.clone() {
            MemberOrigin::Inherited { group_name: g.name, group_full_path: g.full_path }
        } else {
            MemberOrigin::Unknown
        };
        out.push(ProjectMember {
            id: uid, username: user.username, name: user.name, avatar_url: user.avatar_url,
            state: if user.state.is_empty() { "active".into() } else { user.state },
            bot: user.bot,
            status_emoji: user.status.as_ref().and_then(|s| s.emoji.clone()),
            status_message: user.status.and_then(|s| s.message),
            effective_access_level: level, direct_access_level: is_direct.then_some(level),
            is_direct, origin,
            created_by: node.created_by.map(|c| c.username).filter(|s| !s.is_empty()),
            user_created_at: user.created_at, access_granted_at: node.created_at,
            last_activity_on: user.last_activity_on, expires_at: node.expires_at,
        });
    }
    let next = conn.page_info.has_next_page.then_some(conn.page_info.end_cursor).flatten();
    Some((out, next))
}

impl GitLab {
    pub async fn project_members_rich(
        &self, project_id: u64, full_path: &str,
    ) -> Result<MembersLoadResult> {
        let mut by_id: HashMap<u64, ProjectMember> = HashMap::new();
        let mut cursor: Option<String> = None;
        let mut fallback = false;
        for _ in 0..MAX_MEMBER_PAGES {
            let body = json!({
                "query": PROJECT_MEMBERS_QUERY,
                "variables": { "projectPath": full_path, "after": cursor }
            });
            match self.post_graphql(body).await {
                Ok(bytes) => {
                    let Some((items, next)) = parse_graphql_members_page(&bytes, full_path) else {
                        fallback = true;
                        break;
                    };
                    for item in items { merge_member_entry(&mut by_id, item); }
                    match next {
                        Some(nc) if cursor.as_deref() != Some(nc.as_str()) => cursor = Some(nc),
                        _ => break,
                    }
                }
                Err(err) if should_fallback_to_rest(&err) => { fallback = true; break; }
                Err(err) => return Err(err),
            }
        }
        if !fallback {
            return Ok(MembersLoadResult { members: finalize_members(by_id), degraded_to_rest: false });
        }
        let all_path = format!("/projects/{project_id}/members/all?per_page=100");
        let direct_path = format!("/projects/{project_id}/members?per_page=100");
        let (all_res, direct_res) = tokio::join!(
            self.send_paginated::<RestMember>(&all_path, 5),
            self.send_paginated::<RestMember>(&direct_path, 5),
        );
        let all = match all_res {
            Ok(v) => v,
            Err(GitLabError::Http { status: 403 | 404, .. }) => {
                self.send_paginated::<RestMember>(&format!("/projects/{project_id}/users?per_page=100"), 5).await?
            }
            Err(err) => return Err(err),
        };
        let direct = match direct_res {
            Ok(v) => v,
            Err(GitLabError::Http { status: 403 | 404, .. }) => Vec::new(),
            Err(err) => return Err(err),
        };
        Ok(MembersLoadResult { members: merge_rest_members(all, direct, full_path), degraded_to_rest: true })
    }
}
