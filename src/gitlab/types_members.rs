#![allow(dead_code)]

use serde::Deserialize;

use super::permissions::{
    ACCESS_DEVELOPER, ACCESS_GUEST, ACCESS_MAINTAINER, ACCESS_MINIMAL, ACCESS_OWNER,
    ACCESS_PLANNER, ACCESS_REPORTER,
};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum MemberOrigin {
    Direct,
    Inherited {
        group_name: String,
        group_full_path: String,
    },
    InvitedGroup {
        group_name: String,
        group_full_path: String,
    },
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectMember {
    pub id: u64,
    pub username: String,
    pub name: String,
    pub avatar_url: Option<String>,
    pub state: String,
    pub bot: bool,
    pub status_emoji: Option<String>,
    pub status_message: Option<String>,
    pub effective_access_level: u32,
    pub direct_access_level: Option<u32>,
    pub is_direct: bool,
    pub origin: MemberOrigin,
    pub created_by: Option<String>,
    pub user_created_at: Option<String>,
    pub access_granted_at: Option<String>,
    pub last_activity_on: Option<String>,
    pub expires_at: Option<String>,
}

impl ProjectMember {
    pub fn is_blocked(&self) -> bool {
        self.state.eq_ignore_ascii_case("blocked")
    }

    pub fn role_label(&self) -> &'static str {
        access_level_label(self.effective_access_level)
    }

    pub fn role_slug(&self) -> &'static str {
        access_level_slug(self.effective_access_level)
    }
}

#[derive(Debug, Clone, Default)]
pub struct MembersLoadResult {
    pub members: Vec<ProjectMember>,
    pub degraded_to_rest: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MemberTab {
    #[default]
    Members,
    Direct,
    Groups,
    AccessRequests,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MemberSortField {
    #[default]
    Account,
    Role,
    AccessGranted,
    LastActivity,
    Expiration,
}

impl MemberSortField {
    pub const ALL: [Self; 5] = [
        Self::Account,
        Self::Role,
        Self::AccessGranted,
        Self::LastActivity,
        Self::Expiration,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Account => "Account",
            Self::Role => "Role",
            Self::AccessGranted => "Access granted",
            Self::LastActivity => "Last activity",
            Self::Expiration => "Expiration",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct SharedGroup {
    pub group_id: u64,
    #[serde(default)]
    pub group_name: String,
    #[serde(default)]
    pub group_full_path: String,
    #[serde(default)]
    pub group_access_level: u32,
    #[serde(default)]
    pub expires_at: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct AccessRequest {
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
    pub requested_at: Option<String>,
    #[serde(default)]
    pub access_level: u32,
}

pub const ASSIGNABLE_ROLES: [(u32, &str); 6] = [
    (ACCESS_GUEST, "Guest"),
    (ACCESS_PLANNER, "Planner"),
    (ACCESS_REPORTER, "Reporter"),
    (ACCESS_DEVELOPER, "Developer"),
    (ACCESS_MAINTAINER, "Maintainer"),
    (ACCESS_OWNER, "Owner"),
];

pub const fn access_level_label(level: u32) -> &'static str {
    match level {
        50.. => "Owner",
        40..=49 => "Maintainer",
        30..=39 => "Developer",
        20..=29 => "Reporter",
        15..=19 => "Planner",
        10..=14 => "Guest",
        5..=9 => "Minimal Access",
        _ => "No access",
    }
}

pub const fn access_level_slug(level: u32) -> &'static str {
    match level {
        50.. => "owner",
        40..=49 => "maintainer",
        30..=39 => "developer",
        20..=29 => "reporter",
        15..=19 => "planner",
        10..=14 => "guest",
        5..=9 => "minimal",
        _ => "none",
    }
}

pub const fn access_level_description(level: u32) -> &'static str {
    match level {
        50.. => "Full administrative control over project settings, members, and destructive actions.",
        40..=49 => "Manage repository settings, protected branches/tags, CI/CD, and project members.",
        30..=39 => "Push to non-protected branches, open merge requests, and run pipelines.",
        20..=29 => "Read code, create issues, manage labels, and triage work items.",
        15..=19 => "Plan and organize work items, milestones, and boards without code write access.",
        10..=14 => "Create issues, leave comments, and view public project metadata.",
        5..=9 => "Minimal membership required for top-level group visibility only.",
        _ => "No assigned role permissions.",
    }
}

pub fn assignable_roles_for(caller_access_level: u32) -> Vec<(u32, &'static str)> {
    ASSIGNABLE_ROLES
        .into_iter()
        .filter(|(lvl, _)| *lvl <= caller_access_level)
        .collect()
}

pub const fn access_level_constants() -> [u32; 7] {
    [
        ACCESS_MINIMAL,
        ACCESS_GUEST,
        ACCESS_PLANNER,
        ACCESS_REPORTER,
        ACCESS_DEVELOPER,
        ACCESS_MAINTAINER,
        ACCESS_OWNER,
    ]
}
