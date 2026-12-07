use crate::gitlab::time_util::{format_long_date, format_relative};
use crate::gitlab::{EventPushData, ProjectEvent};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivityTargetLink {
    BranchOrTag { git_ref: String, deleted: bool },
    MergeRequest { iid: u64, label: String },
    Issue { iid: u64, label: String },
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

pub fn event_icon_name(ev: &ProjectEvent) -> &'static str {
    if let Some(pd) = &ev.push_data {
        return match pd.ref_type.as_deref() {
            Some("tag") => "tag",
            _ if pd.action.as_deref() == Some("created") || pd.action.as_deref() == Some("removed") => "branch",
            _ => "commit",
        };
    }
    let act = ev.action_name.to_ascii_lowercase();
    if act.contains("comment") || ev.note.is_some() {
        return "comments";
    }
    if act == "joined" || act == "left" || act == "expired" {
        return "user";
    }
    match ev.target_type.as_deref().map(str::to_ascii_lowercase).as_deref() {
        Some("mergerequest") => "merge-request",
        Some("issue") | Some("workitem") => "issues",
        Some("wikipage::meta") | Some("wiki") => "book",
        Some("designmanagement::design") | Some("design") => "media",
        _ => "history",
    }
}

pub fn event_action_phrase(ev: &ProjectEvent) -> String {
    if let Some(pd) = &ev.push_data {
        let ref_kind = pd.ref_type.as_deref().unwrap_or("branch");
        return match pd.action.as_deref() {
            Some("created") => format!("pushed new {ref_kind}"),
            Some("removed") => format!("deleted {ref_kind}"),
            _ => format!("pushed to {ref_kind}"),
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
        return format!("commented on {kind}");
    }
    let act = ev.action_name.trim();
    if act.is_empty() {
        return "updated".into();
    }
    match ev.target_type.as_deref() {
        Some("MergeRequest") => format!("{act} merge request"),
        Some("Issue") | Some("WorkItem") => format!("{act} issue"),
        Some("WikiPage::Meta") => format!("{act} wiki page"),
        Some("DesignManagement::Design") => format!("{act} design"),
        _ => act.to_string(),
    }
}

fn target_link_for_kind(kind: Option<&str>, iid: Option<u64>, title: &str) -> Option<ActivityTargetLink> {
    match (kind, iid) {
        (Some("MergeRequest"), Some(iid)) => {
            let label = if title.is_empty() { format!("!{iid}") } else { format!("!{iid} {title}") };
            Some(ActivityTargetLink::MergeRequest { iid, label })
        }
        (Some("Issue") | Some("WorkItem"), Some(iid)) => {
            let label = if title.is_empty() { format!("#{iid}") } else { format!("#{iid} {title}") };
            Some(ActivityTargetLink::Issue { iid, label })
        }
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
    if let Some(a) = &ev.author {
        return (a.name.clone(), a.username.clone(), a.avatar_url.clone());
    }
    let uname = ev.author_username.clone().unwrap_or_else(|| "unknown".into());
    (uname.clone(), uname, None)
}

pub fn format_event_time(created_at: Option<&str>) -> (String, String) {
    let Some(iso) = created_at.filter(|s| !s.trim().is_empty()) else {
        return (String::new(), String::new());
    };
    let rel = format_relative(iso);
    let exact = match iso.get(11..19) {
        Some(hms) => format!("{} · {hms}", format_long_date(iso)),
        None => format_long_date(iso),
    };
    (rel, exact)
}

pub fn push_extra_commits_label(pd: &EventPushData) -> Option<String> {
    let extra = pd.commit_count.saturating_sub(1);
    (extra > 0).then(|| {
        if extra == 1 {
            "... and 1 more commit.".into()
        } else {
            format!("... and {extra} more commits.")
        }
    })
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
    fn event_target_link_resolves_notes_and_marks_deleted_branches() {
        let mr_note = ProjectEvent {
            target_title: Some("Fix auth".into()),
            note: Some(EventNote { body: Some("LGTM".into()), noteable_type: Some("MergeRequest".into()), noteable_iid: Some(15), ..Default::default() }),
            ..Default::default()
        };
        assert_eq!(event_target_link(&mr_note), Some(ActivityTargetLink::MergeRequest { iid: 15, label: "!15 Fix auth".into() }));

        let deleted = ProjectEvent {
            push_data: Some(EventPushData { action: Some("removed".into()), git_ref: Some("stale-branch".into()), ..Default::default() }),
            ..Default::default()
        };
        assert_eq!(event_target_link(&deleted), Some(ActivityTargetLink::BranchOrTag { git_ref: "stale-branch".into(), deleted: true }));
    }
}
