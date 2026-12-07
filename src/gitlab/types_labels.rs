#![allow(dead_code)]

use serde::{Deserialize, Serialize, Serializer};

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct ProjectLabel {
    pub id: u64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub text_color: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub open_issues_count: u32,
    #[serde(default)]
    pub closed_issues_count: u32,
    #[serde(default)]
    pub open_merge_requests_count: u32,
    #[serde(default)]
    pub subscribed: bool,
    #[serde(default)]
    pub priority: Option<u32>,
    #[serde(default)]
    pub is_project_label: bool,
    #[serde(default)]
    pub archived: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LabelTab {
    #[default]
    Active,
    Archived,
    Subscribed,
}

impl LabelTab {
    pub const ALL: [Self; 3] = [Self::Active, Self::Archived, Self::Subscribed];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
            Self::Subscribed => "subscribed",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Archived => "Archived",
            Self::Subscribed => "Subscribed",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LabelSortField {
    #[default]
    Name,
    MostIssues,
    MostMergeRequests,
    Priority,
}

impl LabelSortField {
    pub const ALL: [Self; 4] = [
        Self::Name,
        Self::MostIssues,
        Self::MostMergeRequests,
        Self::Priority,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::MostIssues => "Most issues",
            Self::MostMergeRequests => "Most merge requests",
            Self::Priority => "Priority",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CreateLabelInput {
    pub name: String,
    pub color: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<u32>,
}

fn serialize_nullable_u32<S: Serializer>(
    value: &Option<Option<u32>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(Some(v)) => serializer.serialize_u32(*v),
        Some(None) | None => serializer.serialize_none(),
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct UpdateLabelInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub new_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "serialize_nullable_u32"
    )]
    pub priority: Option<Option<u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LabelColorPreset {
    pub name: &'static str,
    pub hex: &'static str,
}

pub const LABEL_COLOR_PRESETS: [LabelColorPreset; 14] = [
    LabelColorPreset { name: "Magenta-pink", hex: "#cc338b" },
    LabelColorPreset { name: "Crimson", hex: "#dc143c" },
    LabelColorPreset { name: "Rose red", hex: "#c21e56" },
    LabelColorPreset { name: "Dark coral", hex: "#cd5b45" },
    LabelColorPreset { name: "Carrot orange", hex: "#ed9121" },
    LabelColorPreset { name: "Titanium yellow", hex: "#eee600" },
    LabelColorPreset { name: "Green-cyan", hex: "#009966" },
    LabelColorPreset { name: "Dark sea green", hex: "#8fbc8f" },
    LabelColorPreset { name: "Blue-gray", hex: "#6699cc" },
    LabelColorPreset { name: "Lavender", hex: "#e6e6fa" },
    LabelColorPreset { name: "Steel blue", hex: "#428bca" },
    LabelColorPreset { name: "Royal blue", hex: "#0033cc" },
    LabelColorPreset { name: "Slate gray", hex: "#696969" },
    LabelColorPreset { name: "Charcoal grey", hex: "#36454f" },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DefaultGitLabLabel {
    pub name: &'static str,
    pub color: &'static str,
    pub description: &'static str,
}

pub const DEFAULT_GITLAB_LABELS: [DefaultGitLabLabel; 8] = [
    DefaultGitLabLabel { name: "bug", color: "#cc0033", description: "Something isn't working" },
    DefaultGitLabLabel { name: "confirmed", color: "#d9534f", description: "Issue has been reproduced and confirmed" },
    DefaultGitLabLabel { name: "critical", color: "#ad4363", description: "Urgent issue requiring immediate attention" },
    DefaultGitLabLabel { name: "discussion", color: "#44ad8e", description: "Needs team discussion before implementation" },
    DefaultGitLabLabel { name: "documentation", color: "#f0ad4e", description: "Improvements or additions to documentation" },
    DefaultGitLabLabel { name: "enhancement", color: "#5cb85c", description: "New feature or request" },
    DefaultGitLabLabel { name: "suggestion", color: "#428bca", description: "Proposed idea or improvement" },
    DefaultGitLabLabel { name: "support", color: "#f0ad4e", description: "Further information or assistance requested" },
];
