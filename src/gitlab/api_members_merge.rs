use std::collections::HashMap;

use serde::Deserialize;

use super::error::GitLabError;
use super::types_members::{MemberOrigin, ProjectMember};

#[derive(Deserialize)]
pub(crate) struct RestCreatedBy {
    #[serde(default)]
    pub username: String,
}

#[derive(Deserialize)]
pub(crate) struct RestMember {
    pub id: u64,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub bot: bool,
    #[serde(default)]
    pub access_level: u32,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub created_by: Option<RestCreatedBy>,
}

pub(crate) fn should_fallback_to_rest(err: &GitLabError) -> bool {
    matches!(err, GitLabError::Http { status: 404 | 405 | 501, .. })
}

pub(crate) fn parent_group_parts(full_path: &str) -> Option<(String, String)> {
    let trimmed = full_path.trim_matches('/');
    let (parent, _) = trimmed.rsplit_once('/')?;
    let name = parent.rsplit('/').next().unwrap_or(parent).to_string();
    Some((name, parent.to_string()))
}

pub(crate) fn merge_member_entry(by_id: &mut HashMap<u64, ProjectMember>, inc: ProjectMember) {
    match by_id.get_mut(&inc.id) {
        None => {
            by_id.insert(inc.id, inc);
        }
        Some(cur) => {
            if inc.effective_access_level > cur.effective_access_level {
                cur.effective_access_level = inc.effective_access_level;
                if !cur.is_direct && !inc.is_direct {
                    cur.origin = inc.origin.clone();
                }
            }
            if inc.is_direct {
                cur.is_direct = true;
                cur.direct_access_level = inc.direct_access_level.or(Some(inc.effective_access_level));
                cur.origin = MemberOrigin::Direct;
                cur.expires_at = inc.expires_at;
                cur.created_by = inc.created_by;
                cur.access_granted_at = inc.access_granted_at;
            }
        }
    }
}

pub(crate) fn merge_rest_members(
    all: Vec<RestMember>,
    direct: Vec<RestMember>,
    full_path: &str,
) -> Vec<ProjectMember> {
    let parent = parent_group_parts(full_path);
    let mut by_id: HashMap<u64, ProjectMember> = HashMap::new();
    for m in all {
        let origin = parent.as_ref().map_or(MemberOrigin::Unknown, |(name, path)| {
            MemberOrigin::Inherited {
                group_name: name.clone(),
                group_full_path: path.clone(),
            }
        });
        merge_member_entry(&mut by_id, rest_to_member(m, false, origin));
    }
    for m in direct {
        merge_member_entry(&mut by_id, rest_to_member(m, true, MemberOrigin::Direct));
    }
    finalize_members(by_id)
}

fn rest_to_member(m: RestMember, is_direct: bool, origin: MemberOrigin) -> ProjectMember {
    ProjectMember {
        id: m.id,
        username: m.username,
        name: m.name,
        avatar_url: m.avatar_url,
        state: if m.state.is_empty() { "active".into() } else { m.state },
        bot: m.bot,
        effective_access_level: m.access_level,
        direct_access_level: is_direct.then_some(m.access_level),
        is_direct,
        origin,
        created_by: m.created_by.map(|c| c.username).filter(|s| !s.is_empty()),
        access_granted_at: m.created_at,
        expires_at: m.expires_at,
        ..ProjectMember::default()
    }
}

pub(crate) fn finalize_members(by_id: HashMap<u64, ProjectMember>) -> Vec<ProjectMember> {
    let mut out: Vec<ProjectMember> = by_id.into_values().collect();
    out.sort_by(|a, b| {
        b.effective_access_level
            .cmp(&a.effective_access_level)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });
    out
}
