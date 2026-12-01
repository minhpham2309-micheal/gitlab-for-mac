use std::collections::HashSet;
use std::fs;
use std::io::Write;
#[cfg(unix)]
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::config::HostAuth;

pub const MAX_SAVED_TABS_PER_HOST: usize = 20;
pub const MAX_CONCURRENT_RESTORES: usize = 4;

static TMP_SEQ: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SavedNavTarget {
    Screen,
    OverviewDir {
        git_ref: String,
        path: String,
    },
    RepoFile {
        #[serde(default)]
        git_ref: Option<String>,
        path: String,
        #[serde(default)]
        blob_sha: Option<String>,
        #[serde(default)]
        line: Option<u32>,
    },
    Commits {
        #[serde(default)]
        git_ref: Option<String>,
        #[serde(default)]
        path: Option<String>,
    },
    Pipeline {
        pipeline_id: u64,
    },
    MrDetail {
        iid: u64,
    },
    IssueDetail {
        iid: u64,
    },
    Group {
        #[serde(default)]
        full_path: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedTab {
    pub project_id: u64,
    pub project_path: String,
    pub project_name: String,
    pub screen: String,
    #[serde(default)]
    pub active_ref: Option<String>,
    #[serde(default)]
    pub target: Option<SavedNavTarget>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedHostTabs {
    #[serde(default)]
    pub owner_user: Option<String>,
    #[serde(default)]
    pub tabs: Vec<SavedTab>,
    #[serde(default)]
    pub active_project_id: Option<u64>,
}

impl SavedHostTabs {
    pub fn sanitize(&mut self) {
        let mut seen = HashSet::new();
        self.tabs.retain(|t| t.project_id > 0 && seen.insert(t.project_id));
        if self.tabs.len() > MAX_SAVED_TABS_PER_HOST {
            self.tabs.truncate(MAX_SAVED_TABS_PER_HOST);
        }
        if let Some(active) = self.active_project_id
            && !self.tabs.iter().any(|t| t.project_id == active)
        {
            self.active_project_id = self.tabs.first().map(|t| t.project_id);
        }
    }

    pub fn matches_owner(&self, current_user: Option<&str>) -> bool {
        let saved = self.owner_user.as_deref().map(str::trim).filter(|s| !s.is_empty());
        let active = current_user.map(str::trim).filter(|s| !s.is_empty());
        match (saved, active) {
            (Some(owner), Some(cur)) => owner.eq_ignore_ascii_case(cur),
            (None, None) => true,
            _ => false,
        }
    }
}

pub fn host_session_key(host: &HostAuth) -> String {
    let raw = host.api_host.trim().trim_end_matches('/');
    let base = if raw.is_empty() {
        host.hostname.trim().trim_end_matches('/')
    } else {
        raw
    };
    base.to_ascii_lowercase()
}

pub(crate) fn write_private_file(path: &Path, content: &str) {
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
        #[cfg(unix)]
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    }
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".prefs.{}.{seq}.tmp", std::process::id()));
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    opts.mode(0o600);
    let Ok(mut file) = opts.open(&tmp) else {
        return;
    };
    if file.write_all(content.as_bytes()).is_ok() && file.flush().is_ok() {
        drop(file);
        #[cfg(unix)]
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
        let _ = fs::rename(&tmp, path);
    } else {
        drop(file);
        let _ = fs::remove_file(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::{load_from, save_to, Prefs};

    fn sample_tab(id: u64) -> SavedTab {
        SavedTab {
            project_id: id,
            project_path: format!("acme/repo-{id}"),
            project_name: format!("repo-{id}"),
            screen: "merge_requests".into(),
            active_ref: Some("main".into()),
            target: Some(SavedNavTarget::MrDetail { iid: id }),
        }
    }

    #[test]
    fn sanitize_deduplicates_and_caps_at_limit() {
        let mut host_tabs = SavedHostTabs {
            owner_user: Some("alice".into()),
            tabs: (1..=25).map(sample_tab).chain([sample_tab(2), sample_tab(0)]).collect(),
            active_project_id: Some(25),
        };
        host_tabs.sanitize();
        assert_eq!(host_tabs.tabs.len(), MAX_SAVED_TABS_PER_HOST);
        assert_eq!(host_tabs.tabs[0].project_id, 1);
        assert_eq!(host_tabs.tabs.last().unwrap().project_id, 20);
        assert_eq!(host_tabs.active_project_id, Some(1));
    }

    #[test]
    fn matches_owner_enforces_user_isolation() {
        let owned = SavedHostTabs { owner_user: Some("alice".into()), ..Default::default() };
        assert!(owned.matches_owner(Some("alice")));
        assert!(owned.matches_owner(Some("Alice")));
        assert!(!owned.matches_owner(Some("bob")));
        assert!(!owned.matches_owner(None));

        let unowned = SavedHostTabs::default();
        assert!(!unowned.matches_owner(Some("bob")));
        assert!(unowned.matches_owner(None));
    }

    #[test]
    fn host_session_key_preserves_subpath_instances() {
        let a = HostAuth {
            hostname: "git.example.com".into(),
            api_host: "git.example.com/team-a/".into(),
            api_protocol: "https".into(),
            token: "t".into(),
            user: None,
        };
        let b = HostAuth { api_host: "git.example.com/team-b".into(), ..a.clone() };
        assert_eq!(host_session_key(&a), "git.example.com/team-a");
        assert_ne!(host_session_key(&a), host_session_key(&b));
    }

    #[test]
    fn save_to_writes_atomically_with_0600_mode_and_roundtrips_host_tabs() {
        let dir = std::env::temp_dir().join(format!("glab-prefs-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let file = dir.join("prefs.json");
        let mut prefs = Prefs::default();
        prefs.host_tabs.insert(
            "gitlab.example.com".into(),
            SavedHostTabs {
                owner_user: Some("alice".into()),
                tabs: vec![sample_tab(42)],
                active_project_id: Some(42),
            },
        );
        save_to(&file, &prefs);
        #[cfg(unix)]
        {
            let mode = fs::metadata(&file).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let loaded = load_from(&file);
        assert_eq!(loaded.host_tabs, prefs.host_tabs);
        let _ = fs::remove_dir_all(&dir);
    }
}
