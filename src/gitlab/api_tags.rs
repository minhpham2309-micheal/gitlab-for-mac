use std::path::Path;

use reqwest::Method;

use super::client::GitLab;
use super::error::{GitLabError, Result};
use super::http_util::{send_with_redirects, stream_to_file, MAX_ARTIFACT_BYTES};
use super::tag_util::{tag_archive_filename, ArchiveFormat};

impl GitLab {
    pub async fn delete_tag(&self, project_id: u64, tag_name: &str) -> Result<()> {
        let enc = urlencoding::encode(tag_name);
        self.send_empty(
            Method::DELETE,
            &format!("/projects/{project_id}/repository/tags/{enc}"),
        )
        .await
    }

    pub async fn download_tag_archive(
        &self,
        project_id: u64,
        project_slug: &str,
        tag_name: &str,
        format: ArchiveFormat,
    ) -> Result<String> {
        let dir = dirs::download_dir().ok_or_else(|| {
            GitLabError::Message("macOS Downloads directory is unavailable".into())
        })?;
        self.download_tag_archive_to(project_id, project_slug, tag_name, format, &dir)
            .await
    }

    pub async fn download_tag_archive_to(
        &self,
        project_id: u64,
        project_slug: &str,
        tag_name: &str,
        format: ArchiveFormat,
        dest_dir: &Path,
    ) -> Result<String> {
        let sha_enc = urlencoding::encode(tag_name);
        let ext = format.ext();
        let response = send_with_redirects(
            &self.stream_http,
            Method::GET,
            self.url(&format!(
                "/projects/{project_id}/repository/archive.{ext}?sha={sha_enc}"
            ))?,
            &self.origin,
            &self.auth.token,
            None,
            &[],
        )
        .await?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(GitLabError::from_status_redacted(
                status,
                body,
                Some(&self.auth.token),
            ));
        }
        let filename = tag_archive_filename(project_slug, tag_name, format);
        let path = dest_dir.join(filename);
        stream_to_file(response, &path, MAX_ARTIFACT_BYTES).await?;
        Ok(path.display().to_string())
    }
}
