use crate::gitlab::time_util::{format_long_date, format_relative};
use crate::gitlab::{EventPushData, ProjectEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityIconTone {
    Neutral,
    Success,
    Info,
    Danger,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivityTargetLink {
    BranchOrTag { git_ref: String, deleted: bool },
    MergeRequest { iid: u64, ref_label: String, title: Option<String> },
    Issue { iid: u64, ref_label: String, title: Option<String> },
    Plain(String),
}

pub fn is_valid_sha(raw: &str) -> bool {
    let s = raw.trim();
    (7..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn short_sha(sha: &str) -> &str {
    let s = sha.trim();
    if s.is_ascii() && s.len() >= 8 { &s[..8] } else { s }
}

pub fn rss_feed_url(project_web_url: &str) -> Option<String> {
    let trimmed = project_web_url.trim().trim_end_matches('/');
    (!trimmed.is_empty()).then(|| format!("{trimmed}.atom"))
}

pub fn activity_web_url(project_web_url: &str) -> Option<String> {
    let trimmed = project_web_url.trim().trim_end_matches('/');
    (!trimmed.is_empty()).then(|| format!("{trimmed}/activity"))
}

pub fn compare_url(project_web_url: &str, from_sha: &str, to_sha: &str) -> Option<String> {
    let trimmed = project_web_url.trim().trim_end_matches('/');
    if trimmed.is_empty() || !is_valid_sha(from_sha) || !is_valid_sha(to_sha) {
        return None;
    }
    Some(format!("{trimmed}/-/compare/{}...{}", from_sha.trim(), to_sha.trim()))
}

pub fn event_icon(ev: &ProjectEvent) -> (&'static str, ActivityIconTone) {
    if let Some(pd) = &ev.push_data {
        let is_tag = pd.ref_type.as_deref() == Some("tag");
        return match pd.action.as_deref() {
            Some("created") => (if is_tag { "tag" } else { "branch" }, ActivityIconTone::Success),
            Some("removed" | "deleted") => (if is_tag { "tag" } else { "branch" }, ActivityIconTone::Danger),
            _ => (if is_tag { "tag" } else { "commit" }, ActivityIconTone::Neutral),
        };
    }
    let act = ev.action_name.to_ascii_lowercase();
    if act.contains("comment") || ev.note.is_some() {
        return ("comment", ActivityIconTone::Info);
    }
    match act.as_str() {
        "joined" => return ("user", ActivityIconTone::Success),
        "left" | "expired" => return ("user", ActivityIconTone::Danger),
        "approved" => return ("approval", ActivityIconTone::Success),
        _ => {}
    }
    match ev.target_type.as_deref().map(str::to_ascii_lowercase).as_deref() {
        Some("mergerequest") => match act.as_str() {
            "accepted" | "merged" => ("merge", ActivityIconTone::Info),
            "closed" => ("merge-request-close", ActivityIconTone::Danger),
            "opened" | "reopened" | "created" => ("merge-request-open", ActivityIconTone::Success),
            _ => ("merge-request", ActivityIconTone::Neutral),
        },
        Some("issue") | Some("workitem") => match act.as_str() {
            "closed" => ("issue-close", ActivityIconTone::Danger),
            "opened" | "reopened" | "created" => ("issue-open-m", ActivityIconTone::Success),
            _ => ("issues", ActivityIconTone::Neutral),
        },
        Some("wikipage::meta") | Some("wiki") => ("book", ActivityIconTone::Neutral),
        Some("designmanagement::design") | Some("design") => ("media", ActivityIconTone::Neutral),
        _ => ("history", ActivityIconTone::Neutral),
    }
}

pub fn event_action_phrase(ev: &ProjectEvent) -> String {
    if let Some(pd) = &ev.push_data {
        let ref_kind = pd.ref_type.as_deref().unwrap_or("branch");
        return match pd.action.as_deref() {
            Some("created") => format!("Pushed new {ref_kind}"),
            Some("removed" | "deleted") => format!("Deleted {ref_kind}"),
            _ => format!("Pushed to {ref_kind}"),
        };
    }
    if let Some(note) = &ev.note {
        let kind = match note.noteable_type.as_deref() {
            Some("MergeRequest") => "merge request",
            Some("Issue") | Some("WorkItem") => "issue",
            Some("Commit") => "commit",
            Some("DesignManagement::Design") => "design",
            _ => "discussion",
        };
        return format!("Commented on {kind}");
    }
    let act = ev.action_name.trim();
    if act.is_empty() {
        return "Updated".into();
    }
    let raw = match (act.to_ascii_lowercase().as_str(), ev.target_type.as_deref()) {
        ("accepted", Some("MergeRequest")) => "Accepted merge request".into(),
        ("joined", _) => "Joined project".into(),
        ("left", _) => "Left project".into(),
        (_, Some("MergeRequest")) => format!("{act} merge request"),
        (_, Some("Issue") | Some("WorkItem")) => format!("{act} issue"),
        (_, Some("WikiPage::Meta")) => format!("{act} wiki page"),
        (_, Some("DesignManagement::Design")) => format!("{act} design"),
        _ => act.to_string(),
    };
    let mut chars = raw.chars();
    match chars.next() {
        Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
        None => raw,
    }
}

fn target_link_for_kind(kind: Option<&str>, iid: Option<u64>, title: &str) -> Option<ActivityTargetLink> {
    let title = (!title.is_empty()).then(|| title.to_string());
    match (kind, iid) {
        (Some("MergeRequest"), Some(iid)) => Some(ActivityTargetLink::MergeRequest { iid, ref_label: format!("!{iid}"), title }),
        (Some("Issue") | Some("WorkItem"), Some(iid)) => Some(ActivityTargetLink::Issue { iid, ref_label: format!("#{iid}"), title }),
        _ => None,
    }
}

pub fn event_target_link(ev: &ProjectEvent) -> Option<ActivityTargetLink> {
    if let Some(pd) = &ev.push_data {
        let git_ref = pd.git_ref.as_deref()?.trim();
        if git_ref.is_empty() { return None; }
        let deleted = matches!(pd.action.as_deref(), Some("removed" | "deleted"));
        return Some(ActivityTargetLink::BranchOrTag { git_ref: git_ref.to_string(), deleted });
    }
    let title = ev.target_title.as_deref().unwrap_or("").trim();
    if let Some(note) = &ev.note
        && let Some(link) = target_link_for_kind(note.noteable_type.as_deref(), note.noteable_iid.or(ev.target_iid), title)
    {
        return Some(link);
    }
    target_link_for_kind(ev.target_type.as_deref(), ev.target_iid, title)
        .or_else(|| (!title.is_empty()).then(|| ActivityTargetLink::Plain(title.to_string())))
}

pub fn event_author_display(ev: &ProjectEvent) -> (String, String, Option<String>) {
    if let Some(a) = &ev.author { return (a.name.clone(), a.username.clone(), a.avatar_url.clone()); }
    let uname = ev.author_username.clone().unwrap_or_else(|| "unknown".into());
    (uname.clone(), uname, None)
}

pub fn format_event_time(created_at: Option<&str>) -> (String, String) {
    let Some(iso) = created_at.filter(|s| !s.trim().is_empty()) else { return (String::new(), String::new()); };
    let rel = format_relative(iso);
    let exact = match iso.get(11..19) { Some(hms) => format!("{} · {hms}", format_long_date(iso)), None => format_long_date(iso) };
    (rel, exact)
}

pub fn push_extra_commits_label(pd: &EventPushData) -> Option<String> {
    let extra = pd.commit_count.saturating_sub(1);
    (extra > 0).then(|| if extra == 1 { "... and 1 more commit.".into() } else { format!("... and {extra} more commits.") })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gitlab::EventNote;

    #[test]
    fn url_builders_trim_slashes_and_reject_sha_path_injection() {
        assert_eq!(rss_feed_url("https://gitlab.example.com/acme/app/").as_deref(), Some("https://gitlab.example.com/acme/app.atom"));
        assert_eq!(
            compare_url("https://gitlab.example.com/acme/app/", "deadbeef", "cafebabe").as_deref(),
            Some("https://gitlab.example.com/acme/app/-/compare/deadbeef...cafebabe"),
        );
        assert!(compare_url("https://gitlab.example.com/acme/app", "../../merge", "cafebabe").is_none());
        assert!(compare_url("https://gitlab.example.com/acme/app", "deadbeef", "bad/sha").is_none());
    }

    #[test]
    fn event_target_and_icons_separate_ref_from_title_and_color_actions() {
        let mr_note = ProjectEvent {
            target_title: Some("Fix auth".into()),
            note: Some(EventNote { body: Some("LGTM".into()), noteable_type: Some("MergeRequest".into()), noteable_iid: Some(15), ..Default::default() }),
            ..Default::default()
        };
        assert_eq!(
            event_target_link(&mr_note),
            Some(ActivityTargetLink::MergeRequest { iid: 15, ref_label: "!15".into(), title: Some("Fix auth".into()) }),
        );
        let merged = ProjectEvent { action_name: "accepted".into(), target_type: Some("MergeRequest".into()), ..Default::default() };
        assert_eq!(event_icon(&merged), ("merge", ActivityIconTone::Info));
        assert_eq!(event_action_phrase(&merged), "Accepted merge request");
        let deleted = ProjectEvent {
            push_data: Some(EventPushData { action: Some("removed".into()), git_ref: Some("stale-branch".into()), ..Default::default() }),
            ..Default::default()
        };
        assert_eq!(event_icon(&deleted), ("branch", ActivityIconTone::Danger));
        assert_eq!(event_target_link(&deleted), Some(ActivityTargetLink::BranchOrTag { git_ref: "stale-branch".into(), deleted: true }));
    }
}
