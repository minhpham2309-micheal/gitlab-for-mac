use std::collections::HashSet;

use super::client::GitLab;
use super::error::Result;
use super::types_activity::{ActivityFilterTab, ActivityPage, ProjectEvent};

pub(crate) fn build_events_path(
    project_id: u64,
    extra: Option<(&str, &str)>,
    page: usize,
    per_page: usize,
) -> String {
    let page = page.max(1);
    let per_page = per_page.clamp(1, 100);
    let mut path = format!("/projects/{project_id}/events?per_page={per_page}&page={page}");
    if let Some((k, v)) = extra {
        path.push('&');
        path.push_str(k);
        path.push('=');
        path.push_str(v);
    }
    path
}

pub(crate) fn merge_team_events(
    joined: Vec<ProjectEvent>,
    left: Vec<ProjectEvent>,
    expired: Vec<ProjectEvent>,
) -> Vec<ProjectEvent> {
    let mut seen = HashSet::new();
    let mut merged = Vec::with_capacity(joined.len() + left.len() + expired.len());
    for ev in joined.into_iter().chain(left).chain(expired) {
        if ev.id == 0 || seen.insert(ev.id) {
            merged.push(ev);
        }
    }
    merged.sort_by(|a, b| {
        b.created_at
            .as_deref()
            .unwrap_or("")
            .cmp(a.created_at.as_deref().unwrap_or(""))
            .then_with(|| b.id.cmp(&a.id))
    });
    merged
}

impl GitLab {
    pub async fn project_events_page(
        &self,
        project_id: u64,
        filter: ActivityFilterTab,
        page: usize,
        per_page: usize,
    ) -> Result<ActivityPage> {
        let page = page.max(1);
        let per_page = per_page.clamp(1, 100);
        if filter == ActivityFilterTab::Team {
            let p_joined = build_events_path(project_id, Some(("action", "joined")), page, per_page);
            let p_left = build_events_path(project_id, Some(("action", "left")), page, per_page);
            let p_expired = build_events_path(project_id, Some(("action", "expired")), page, per_page);
            let (r_joined, r_left, r_expired) = tokio::join!(
                self.send_page::<ProjectEvent>(&p_joined),
                self.send_page::<ProjectEvent>(&p_left),
                self.send_page::<ProjectEvent>(&p_expired),
            );
            let (joined, _, next_j) = r_joined?;
            let (left, _, next_l) = r_left?;
            let (expired, _, next_e) = r_expired?;
            let next_page = next_j.or(next_l).or(next_e);
            let items = merge_team_events(joined, left, expired);
            return Ok(ActivityPage { items, page, per_page, next_page });
        }

        let path = build_events_path(project_id, filter.query_param(), page, per_page);
        let (items, _, next_page) = self.send_page::<ProjectEvent>(&path).await?;
        Ok(ActivityPage { items, page, per_page, next_page })
    }
}
