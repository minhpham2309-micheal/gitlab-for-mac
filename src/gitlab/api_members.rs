use reqwest::Method;
use serde_json::{json, Value};

use super::client::GitLab;
use super::error::{GitLabError, Result};
use super::types::User;
use super::types_group::Group;
use super::types_members::AccessRequest;

pub(crate) fn build_update_member_payload(
    access_level: u32,
    expires_at: Option<Option<&str>>,
) -> Value {
    let mut obj = serde_json::Map::new();
    obj.insert("access_level".into(), json!(access_level));
    if let Some(exp) = expires_at {
        match exp.map(str::trim).filter(|s| !s.is_empty()) {
            Some(date) => { obj.insert("expires_at".into(), json!(date)); }
            None => { obj.insert("expires_at".into(), Value::Null); }
        }
    }
    Value::Object(obj)
}

pub(crate) fn build_shareable_groups_path(query: &str) -> String {
    let q = query.trim();
    if q.is_empty() {
        "/groups?min_access_level=10&order_by=name&sort=asc&per_page=30".into()
    } else {
        format!(
            "/groups?min_access_level=10&search={}&order_by=name&sort=asc&per_page=30",
            urlencoding::encode(q)
        )
    }
}

impl GitLab {
    pub async fn search_users(&self, query: &str) -> Result<Vec<User>> {
        let q = query.trim();
        let path = if q.is_empty() {
            "/users?active=true&per_page=20".into()
        } else {
            format!("/users?search={}&active=true&per_page=20", urlencoding::encode(q))
        };
        self.send(Method::GET, &path).await
    }

    pub async fn search_shareable_groups(&self, query: &str) -> Result<Vec<Group>> {
        let path = build_shareable_groups_path(query);
        self.send(Method::GET, &path).await
    }

    pub async fn add_project_member(
        &self,
        project_id: u64,
        user_id: u64,
        access_level: u32,
        expires_at: Option<&str>,
    ) -> Result<Value> {
        let mut body = json!({ "user_id": user_id, "access_level": access_level });
        if let Some(date) = expires_at.map(str::trim).filter(|s| !s.is_empty()) {
            body["expires_at"] = json!(date);
        }
        self.send_body(Method::POST, &format!("/projects/{project_id}/members"), Some(body))
            .await
    }

    pub async fn update_project_member(
        &self,
        project_id: u64,
        user_id: u64,
        access_level: u32,
        expires_at: Option<Option<&str>>,
    ) -> Result<Value> {
        let body = build_update_member_payload(access_level, expires_at);
        self.send_body(
            Method::PUT,
            &format!("/projects/{project_id}/members/{user_id}"),
            Some(body),
        )
        .await
    }

    pub async fn remove_project_member(&self, project_id: u64, user_id: u64) -> Result<()> {
        self.send_empty(Method::DELETE, &format!("/projects/{project_id}/members/{user_id}"))
            .await
    }

    pub async fn share_project_with_group(
        &self,
        project_id: u64,
        group_id: u64,
        group_access: u32,
        expires_at: Option<&str>,
    ) -> Result<()> {
        let mut body = json!({ "group_id": group_id, "group_access": group_access });
        if let Some(date) = expires_at.map(str::trim).filter(|s| !s.is_empty()) {
            body["expires_at"] = json!(date);
        }
        let _: Value = self
            .send_body(Method::POST, &format!("/projects/{project_id}/share"), Some(body))
            .await?;
        Ok(())
    }

    pub async fn unshare_project_group(&self, project_id: u64, group_id: u64) -> Result<()> {
        self.send_empty(Method::DELETE, &format!("/projects/{project_id}/share/{group_id}"))
            .await
    }

    pub async fn project_access_requests(&self, project_id: u64) -> Result<Vec<AccessRequest>> {
        let path = format!("/projects/{project_id}/access_requests?per_page=100");
        match self.send::<Vec<AccessRequest>>(Method::GET, &path).await {
            Ok(v) => Ok(v),
            Err(GitLabError::Http { status: 403 | 404, .. }) => Ok(Vec::new()),
            Err(err) => Err(err),
        }
    }

    pub async fn approve_access_request(
        &self,
        project_id: u64,
        user_id: u64,
        access_level: u32,
    ) -> Result<()> {
        let _: Value = self
            .send_body(
                Method::PUT,
                &format!("/projects/{project_id}/access_requests/{user_id}/approve"),
                Some(json!({ "access_level": access_level })),
            )
            .await?;
        Ok(())
    }

    pub async fn deny_access_request(&self, project_id: u64, user_id: u64) -> Result<()> {
        self.send_empty(
            Method::DELETE,
            &format!("/projects/{project_id}/access_requests/{user_id}"),
        )
        .await
    }
}
