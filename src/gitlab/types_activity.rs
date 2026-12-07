#![allow(dead_code)]

use serde::Deserialize;

use super::types::User;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct EventPushData {
    #[serde(default)]
    pub commit_count: u64,
    #[serde(default)]
    pub action: Option<String>,
    #[serde(default)]
    pub ref_type: Option<String>,
    #[serde(default)]
    pub commit_from: Option<String>,
    #[serde(default)]
    pub commit_to: Option<String>,
    #[serde(default, rename = "ref")]
    pub git_ref: Option<String>,
    #[serde(default)]
    pub commit_title: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct EventNote {
    #[serde(default)]
    pub id: Option<u64>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub noteable_type: Option<String>,
    #[serde(default)]
    pub noteable_id: Option<u64>,
    #[serde(default)]
    pub noteable_iid: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProjectEvent {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub action_name: String,
    #[serde(default)]
    pub target_id: Option<u64>,
    #[serde(default)]
    pub target_iid: Option<u64>,
    #[serde(default)]
    pub target_type: Option<String>,
    #[serde(default)]
    pub target_title: Option<String>,
    #[serde(default)]
    pub author_id: Option<u64>,
    #[serde(default)]
    pub author_username: Option<String>,
    #[serde(default)]
    pub author: Option<User>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub push_data: Option<EventPushData>,
    #[serde(default)]
    pub note: Option<EventNote>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ActivityFilterTab {
    #[default]
    All,
    Push,
    Merge,
    Issue,
    Comments,
    Wiki,
    Designs,
    Team,
}

impl ActivityFilterTab {
    pub const ALL: [Self; 8] = [
        Self::All,
        Self::Push,
        Self::Merge,
        Self::Issue,
        Self::Comments,
        Self::Wiki,
        Self::Designs,
        Self::Team,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Push => "push",
            Self::Merge => "merge",
            Self::Issue => "issue",
            Self::Comments => "comments",
            Self::Wiki => "wiki",
            Self::Designs => "designs",
            Self::Team => "team",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Push => "Push events",
            Self::Merge => "Merge events",
            Self::Issue => "Issue events",
            Self::Comments => "Comments",
            Self::Wiki => "Wiki",
            Self::Designs => "Designs",
            Self::Team => "Team",
        }
    }

    pub const fn query_param(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::All | Self::Team => None,
            Self::Push => Some(("action", "pushed")),
            Self::Merge => Some(("target_type", "merge_request")),
            Self::Issue => Some(("target_type", "issue")),
            Self::Comments => Some(("action", "commented")),
            Self::Wiki => Some(("target_type", "wiki")),
            Self::Designs => Some(("target_type", "design")),
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }
}

#[derive(Debug, Clone, Default)]
pub struct ActivityPage {
    pub items: Vec<ProjectEvent>,
    pub page: usize,
    pub per_page: usize,
    pub next_page: Option<usize>,
}
