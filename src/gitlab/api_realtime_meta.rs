use reqwest::Method;
use serde::Deserialize;
use serde_json::json;

use super::api_mr_checks::graphql_url_from_api_base;
use super::client::GitLab;
use super::error::Result;
use super::http_util::send_with_redirects;
use super::realtime::queries::{parse_gid_numeric_id, pipeline_gid};
use super::Issue;

const NAMESPACE_GID_QUERY: &str = r#"
query($fullPath: ID!) {
  namespace(fullPath: $fullPath) {
    id
  }
}
"#;

const PIPELINE_STAGES_QUERY: &str = r#"
query($projectPath: ID!, $pipelineId: CiPipelineID!) {
  project(fullPath: $projectPath) {
    pipeline(id: $pipelineId) {
      stages {
        nodes {
          id
        }
      }
    }
  }
}
"#;

#[derive(Deserialize)]
struct NamespaceResp {
    #[serde(default)]
    data: Option<NamespaceData>,
    #[serde(default)]
    errors: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct NamespaceData {
    namespace: Option<IdNode>,
}

#[derive(Deserialize)]
struct StagesResp {
    #[serde(default)]
    data: Option<StagesData>,
    #[serde(default)]
    errors: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct StagesData {
    project: Option<StagesProject>,
}

#[derive(Deserialize)]
struct StagesProject {
    pipeline: Option<StagesPipeline>,
}

#[derive(Deserialize)]
struct StagesPipeline {
    stages: Option<StagesConn>,
}

#[derive(Deserialize)]
struct StagesConn {
    #[serde(default)]
    nodes: Vec<IdNode>,
}

#[derive(Deserialize)]
struct IdNode {
    id: String,
}

pub(crate) fn parse_namespace_gid_response(bytes: &[u8]) -> Option<String> {
    let parsed: NamespaceResp = serde_json::from_slice(bytes).ok()?;
    if !parsed.errors.is_empty() {
        return None;
    }
    parsed.data?.namespace.map(|n| n.id).filter(|s| !s.is_empty())
}

pub(crate) fn parse_pipeline_stage_ids_response(bytes: &[u8]) -> Vec<u64> {
    let Ok(parsed) = serde_json::from_slice::<StagesResp>(bytes) else {
        return Vec::new();
    };
    if !parsed.errors.is_empty() {
        return Vec::new();
    }
    parsed
        .data
        .and_then(|d| d.project)
        .and_then(|p| p.pipeline)
        .and_then(|p| p.stages)
        .map(|s| s.nodes.iter().filter_map(|n| parse_gid_numeric_id(&n.id)).collect())
        .unwrap_or_default()
}

impl GitLab {
    async fn post_graphql_bytes(&self, body: serde_json::Value) -> Option<Vec<u8>> {
        let url = graphql_url_from_api_base(&self.api_base).ok()?;
        let payload = serde_json::to_vec(&body).ok()?;
        let response = send_with_redirects(
            &self.http,
            Method::POST,
            url,
            &self.origin,
            &self.auth.token,
            Some(payload),
            &[],
        )
        .await
        .ok()?;
        if !response.status().is_success() {
            return None;
        }
        response.bytes().await.ok().map(|b| b.to_vec())
    }

    pub async fn project_namespace_gid(&self, project_path: &str) -> Option<String> {
        let bytes = self
            .post_graphql_bytes(json!({
                "query": NAMESPACE_GID_QUERY,
                "variables": { "fullPath": project_path }
            }))
            .await?;
        parse_namespace_gid_response(&bytes)
    }

    pub async fn pipeline_stage_ids(&self, project_path: &str, pipeline_id: u64) -> Vec<u64> {
        let Some(bytes) = self
            .post_graphql_bytes(json!({
                "query": PIPELINE_STAGES_QUERY,
                "variables": { "projectPath": project_path, "pipelineId": pipeline_gid(pipeline_id) }
            }))
            .await
        else {
            return Vec::new();
        };
        parse_pipeline_stage_ids_response(&bytes)
    }

    pub async fn issue_detail(&self, project_id: u64, iid: u64) -> Result<Issue> {
        self.send(Method::GET, &format!("/projects/{project_id}/issues/{iid}")).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_namespace_gid_and_stage_ids() {
        let ns = br#"{"data":{"namespace":{"id":"gid://gitlab/Namespaces::ProjectNamespace/42"}}}"#;
        assert_eq!(
            parse_namespace_gid_response(ns).as_deref(),
            Some("gid://gitlab/Namespaces::ProjectNamespace/42")
        );
        let stages = br#"{"data":{"project":{"pipeline":{"stages":{"nodes":[{"id":"gid://gitlab/Ci::Stage/10"},{"id":"gid://gitlab/Ci::Stage/20"}]}}}}}"#;
        assert_eq!(parse_pipeline_stage_ids_response(stages), vec![10, 20]);
    }
}
