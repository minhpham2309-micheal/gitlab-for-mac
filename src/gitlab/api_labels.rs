use reqwest::Method;
use serde_json::json;

use super::client::GitLab;
use super::error::{GitLabError, Result};
use super::types_labels::{
    CreateLabelInput, ProjectLabel, UpdateLabelInput, DEFAULT_GITLAB_LABELS,
};

pub(crate) fn is_label_already_exists_error(err: &GitLabError) -> bool {
    match err {
        GitLabError::Http { status: 409, .. } => true,
        GitLabError::Http { status: 400, body } => {
            body.to_ascii_lowercase().contains("already exists")
        }
        _ => false,
    }
}

impl GitLab {
    pub async fn project_labels(&self, project_id: u64, archived: bool) -> Result<Vec<ProjectLabel>> {
        let path = format!(
            "/projects/{project_id}/labels?with_counts=true&include_ancestor_groups=true&archived={archived}&per_page=100"
        );
        let mut labels: Vec<ProjectLabel> = self.send_paginated(&path, 5).await?;
        labels.retain(|l| l.archived == archived);
        Ok(labels)
    }

    pub async fn create_label(
        &self,
        project_id: u64,
        input: &CreateLabelInput,
    ) -> Result<ProjectLabel> {
        self.send_body(Method::POST, &format!("/projects/{project_id}/labels"), Some(input))
            .await
    }

    pub async fn update_label(
        &self,
        project_id: u64,
        label_id: u64,
        input: &UpdateLabelInput,
    ) -> Result<ProjectLabel> {
        self.send_body(
            Method::PUT,
            &format!("/projects/{project_id}/labels/{label_id}"),
            Some(input),
        )
        .await
    }

    pub async fn delete_label(&self, project_id: u64, label_id: u64) -> Result<()> {
        self.send_empty(Method::DELETE, &format!("/projects/{project_id}/labels/{label_id}"))
            .await
    }

    pub async fn subscribe_label(&self, project_id: u64, label_id: u64) -> Result<ProjectLabel> {
        self.send_body(
            Method::POST,
            &format!("/projects/{project_id}/labels/{label_id}/subscribe"),
            Some(json!({})),
        )
        .await
    }

    pub async fn unsubscribe_label(&self, project_id: u64, label_id: u64) -> Result<ProjectLabel> {
        self.send_body(
            Method::POST,
            &format!("/projects/{project_id}/labels/{label_id}/unsubscribe"),
            Some(json!({})),
        )
        .await
    }

    pub async fn promote_label(&self, project_id: u64, label_id: u64) -> Result<ProjectLabel> {
        self.send_body(
            Method::PUT,
            &format!("/projects/{project_id}/labels/{label_id}/promote"),
            Some(json!({})),
        )
        .await
    }

    pub async fn generate_default_labels(&self, project_id: u64) -> Result<usize> {
        let mut created = 0usize;
        for def in DEFAULT_GITLAB_LABELS {
            let input = CreateLabelInput {
                name: def.name.into(),
                color: def.color.into(),
                description: Some(def.description.into()),
                priority: None,
            };
            match self.create_label(project_id, &input).await {
                Ok(_) => created += 1,
                Err(err) if is_label_already_exists_error(&err) => {}
                Err(err) => return Err(err),
            }
        }
        Ok(created)
    }
}
