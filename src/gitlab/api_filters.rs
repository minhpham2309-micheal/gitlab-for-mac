//! UI-free GitLab REST v4 filter query parameters for Merge Requests & Issues (Wave 3).
//!
//! Maps Pajamas `GlFilteredSearch` `=` and `!=` tokens cleanly onto GitLab REST query
//! parameters (`author_username`, `assignee_username`, `labels`, `milestone`,
//! `not[author_username]`, `not[labels]`, `not[milestone]`).

use super::client::GitLab;
use super::error::Result;
use super::types::Issue;

/// Typed positive (`=`) and negated (`!=`) GitLab REST v4 list filter parameters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MrFilterParams {
    pub author_username: Option<String>,
    pub assignee_username: Option<String>,
    pub labels: Vec<String>,
    pub milestone: Option<String>,
    pub not_author_username: Option<String>,
    pub not_labels: Vec<String>,
    pub not_milestone: Option<String>,
}

impl MrFilterParams {
    pub fn is_empty(&self) -> bool {
        self.author_username.is_none()
            && self.assignee_username.is_none()
            && self.labels.is_empty()
            && self.milestone.is_none()
            && self.not_author_username.is_none()
            && self.not_labels.is_empty()
            && self.not_milestone.is_none()
    }

    /// Build from `(key, is_negated, value)` pairs emitted by Pajamas `GlFilteredSearch`.
    pub fn from_filter_pairs<'a>(pairs: impl IntoIterator<Item = (&'a str, bool, &'a str)>) -> Self {
        let mut out = Self::default();
        for (key, neg, raw_val) in pairs {
            let val = raw_val.trim().trim_start_matches('@');
            if val.is_empty() { continue; }
            match (key.to_ascii_lowercase().as_str(), neg) {
                ("author", false) => out.author_username = Some(val.to_string()),
                ("author", true) => out.not_author_username = Some(val.to_string()),
                ("assignee", false) => out.assignee_username = Some(val.to_string()),
                ("label", false) => out.labels.push(val.to_string()),
                ("label", true) => out.not_labels.push(val.to_string()),
                ("milestone", false) => out.milestone = Some(val.to_string()),
                ("milestone", true) => out.not_milestone = Some(val.to_string()),
                _ => {}
            }
        }
        out
    }

    /// Append URL-encoded GitLab REST v4 filter query parameters to `path`.
    pub fn append_to_query(&self, path: &mut String) {
        let mut push_kv = |k: &str, v: &str| {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                path.push('&');
                path.push_str(k);
                path.push('=');
                path.push_str(&urlencoding::encode(trimmed));
            }
        };
        if let Some(a) = &self.author_username { push_kv("author_username", a); }
        if let Some(a) = &self.assignee_username { push_kv("assignee_username", a); }
        if !self.labels.is_empty() { push_kv("labels", &self.labels.join(",")); }
        if let Some(m) = &self.milestone { push_kv("milestone", m); }
        if let Some(na) = &self.not_author_username { push_kv("not[author_username]", na); }
        if !self.not_labels.is_empty() { push_kv("not[labels]", &self.not_labels.join(",")); }
        if let Some(nm) = &self.not_milestone { push_kv("not[milestone]", nm); }
    }
}

/// Paginated & filtered Issues REST v4 query specification.
#[derive(Debug, Clone)]
pub struct IssueListQuery {
    pub state: String,
    pub search: String,
    pub filters: MrFilterParams,
    pub page: usize,
    pub per_page: usize,
}

impl Default for IssueListQuery {
    fn default() -> Self {
        Self {
            state: "opened".into(),
            search: String::new(),
            filters: MrFilterParams::default(),
            page: 1,
            per_page: 25,
        }
    }
}

/// Paginated Issues response page.
#[derive(Debug, Clone, Default)]
pub struct IssuePage {
    pub items: Vec<Issue>,
    pub page: usize,
    pub per_page: usize,
    pub total: Option<u32>,
    pub next_page: Option<usize>,
}

/// Build the GitLab REST v4 `/projects/{id}/issues` query path from [`IssueListQuery`].
pub fn build_issues_page_path(project_id: u64, q: &IssueListQuery) -> String {
    let state = urlencoding::encode(&q.state);
    let page = q.page.max(1);
    let per_page = q.per_page.clamp(1, 100);
    let mut path = format!("/projects/{project_id}/issues?state={state}&per_page={per_page}&page={page}");
    if !q.search.trim().is_empty() {
        path.push_str("&search=");
        path.push_str(&urlencoding::encode(q.search.trim()));
    }
    q.filters.append_to_query(&mut path);
    path
}

impl GitLab {
    /// Fetch a filtered & paginated list of project issues via REST v4.
    pub async fn issues_page(&self, project_id: u64, q: &IssueListQuery) -> Result<IssuePage> {
        let page = q.page.max(1);
        let per_page = q.per_page.clamp(1, 100);
        let path = build_issues_page_path(project_id, q);
        let (items, total, next_page) = self.send_page::<Issue>(&path).await?;
        Ok(IssuePage { items, page, per_page, total, next_page })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_positive_and_negated_rest_v4_filter_params() {
        let filters = MrFilterParams::from_filter_pairs([
            ("author", false, "@alice"),
            ("assignee", false, "bob"),
            ("label", false, "priority::1"),
            ("label", false, "ui"),
            ("milestone", false, "v1.0"),
            ("author", true, "bot"),
            ("label", true, "wip"),
            ("milestone", true, "backlog"),
        ]);
        let q = IssueListQuery {
            state: "opened".into(),
            search: "pajamas".into(),
            filters,
            page: 2,
            per_page: 20,
        };
        let path = build_issues_page_path(42, &q);
        assert!(path.starts_with("/projects/42/issues?state=opened&per_page=20&page=2&search=pajamas"));
        assert!(path.contains("&author_username=alice"));
        assert!(path.contains("&assignee_username=bob"));
        assert!(path.contains("&labels=priority%3A%3A1%2Cui"));
        assert!(path.contains("&milestone=v1.0"));
        assert!(path.contains("&not[author_username]=bot"));
        assert!(path.contains("&not[labels]=wip"));
        assert!(path.contains("&not[milestone]=backlog"));
    }
}
