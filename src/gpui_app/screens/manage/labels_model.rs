use crate::gitlab::{LabelSortField, LabelTab, ProjectLabel, SortDir};

pub const DEFAULT_LABEL_HEX: &str = "#6699cc";

pub fn is_valid_label_hex(raw: &str) -> bool {
    let s = raw.trim();
    let hex = s.strip_prefix('#').unwrap_or(s);
    hex.is_ascii()
        && matches!(hex.len(), 3 | 6)
        && hex.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn normalize_label_hex(raw: &str) -> Option<String> {
    if !is_valid_label_hex(raw) {
        return None;
    }
    let hex = raw.trim().trim_start_matches('#').to_ascii_lowercase();
    Some(format!("#{hex}"))
}

pub fn preview_label_hex(raw: &str) -> String {
    normalize_label_hex(raw).unwrap_or_else(|| DEFAULT_LABEL_HEX.to_string())
}

pub fn labels_web_url(project_web_url: &str) -> Option<String> {
    let trimmed = project_web_url.trim().trim_end_matches('/');
    (!trimmed.is_empty()).then(|| format!("{trimmed}/-/labels"))
}

pub fn filter_and_sort_labels(
    labels: &[ProjectLabel],
    tab: LabelTab,
    query: &str,
    sort_field: LabelSortField,
    sort_dir: SortDir,
) -> (Vec<ProjectLabel>, Vec<ProjectLabel>) {
    let q = query.trim().to_ascii_lowercase();
    let matched: Vec<ProjectLabel> = labels
        .iter()
        .filter(|l| match tab {
            LabelTab::Active => !l.archived,
            LabelTab::Archived => l.archived,
            LabelTab::Subscribed => !l.archived && l.subscribed,
        })
        .filter(|l| {
            q.is_empty()
                || l.name.to_ascii_lowercase().contains(&q)
                || l.description
                    .as_deref()
                    .is_some_and(|d| d.to_ascii_lowercase().contains(&q))
        })
        .cloned()
        .collect();

    let (mut prioritized, mut other): (Vec<ProjectLabel>, Vec<ProjectLabel>) =
        matched.into_iter().partition(|l| l.priority.is_some());
    prioritized.sort_by(|a, b| {
        a.priority
            .unwrap_or(u32::MAX)
            .cmp(&b.priority.unwrap_or(u32::MAX))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });
    other.sort_by(|a, b| {
        let ord = match sort_field {
            LabelSortField::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            LabelSortField::MostIssues => {
                (a.open_issues_count + a.closed_issues_count)
                    .cmp(&(b.open_issues_count + b.closed_issues_count))
            }
            LabelSortField::MostMergeRequests => {
                a.open_merge_requests_count.cmp(&b.open_merge_requests_count)
            }
            LabelSortField::Priority => a
                .priority
                .unwrap_or(u32::MAX)
                .cmp(&b.priority.unwrap_or(u32::MAX))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        };
        let dir_ord = match sort_dir {
            SortDir::Asc => ord,
            SortDir::Desc => ord.reverse(),
        };
        dir_ord.then_with(|| a.id.cmp(&b.id))
    });

    (prioritized, other)
}
