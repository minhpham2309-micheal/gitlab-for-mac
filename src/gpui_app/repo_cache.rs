#![allow(dead_code)]

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use gpui_kit::{App, Global};

use crate::gitlab::{
    LanguageSlice, ProjectDetail, ProjectOverviewCounts, RepoBlob, RepoTreeEntry,
};

const MAX_BLOBS: usize = 256;
const MAX_BLOB_BYTES: usize = 64 * 1024 * 1024;
const MAX_TREES: usize = 128;
const MAX_INDEXES: usize = 16;
const MAX_DETAILS: usize = 32;
pub const MUTABLE_CACHE_TTL: Duration = Duration::from_secs(15);

type BlobKey = (String, u64, String);
type TreeKey = (String, u64, String, String);
type IndexKey = (String, u64, String);
type DetailKey = (String, u64);

#[derive(Clone)]
pub struct CachedTree {
    pub entries: Vec<RepoTreeEntry>,
    pub commits_hydrated: bool,
    pub server_supports_commits: bool,
}

#[derive(Clone)]
pub struct CachedProjectMeta {
    pub detail: ProjectDetail,
    pub languages: Vec<LanguageSlice>,
    pub counts: ProjectOverviewCounts,
}

#[derive(Default)]
struct RepoCacheInner {
    generation: u64,
    blobs: HashMap<BlobKey, (RepoBlob, usize)>,
    blob_order: VecDeque<BlobKey>,
    blob_bytes: usize,
    trees: HashMap<TreeKey, (CachedTree, Instant)>,
    tree_order: VecDeque<TreeKey>,
    indexes: HashMap<IndexKey, ((Vec<RepoTreeEntry>, bool), Instant)>,
    index_order: VecDeque<IndexKey>,
    details: HashMap<DetailKey, (CachedProjectMeta, Instant)>,
    detail_order: VecDeque<DetailKey>,
}

#[derive(Clone)]
pub struct RepoCache {
    inner: Arc<RwLock<RepoCacheInner>>,
}

impl Global for RepoCache {}
impl Default for RepoCache {
    fn default() -> Self { Self::new() }
}

fn touch<K: PartialEq>(order: &mut VecDeque<K>, key: K) {
    if let Some(pos) = order.iter().position(|k| k == &key) { order.remove(pos); }
    order.push_back(key);
}

fn insert_bounded<K: Eq + std::hash::Hash + Clone, V>(
    map: &mut HashMap<K, V>, order: &mut VecDeque<K>, key: K, val: V, max: usize,
) {
    map.insert(key.clone(), val);
    touch(order, key);
    while map.len() > max {
        if let Some(old) = order.pop_front() { map.remove(&old); } else { break; }
    }
}

fn get_with_ttl<K: Eq + std::hash::Hash + Clone, V: Clone>(
    map: &mut HashMap<K, (V, Instant)>, order: &mut VecDeque<K>, key: K, ttl: Duration,
) -> Option<V> {
    let expired = map.get(&key).is_some_and(|(_, ts)| ts.elapsed() > ttl);
    if expired {
        map.remove(&key);
        order.retain(|k| k != &key);
        return None;
    }
    let val = map.get(&key).map(|(v, _)| v.clone())?;
    touch(order, key);
    Some(val)
}

impl RepoCache {
    pub fn new() -> Self {
        Self { inner: Arc::new(RwLock::new(RepoCacheInner { generation: 1, ..Default::default() })) }
    }

    pub fn init(cx: &mut App) {
        if cx.try_global::<Self>().is_none() { cx.set_global(Self::new()); }
    }

    pub fn generation(&self) -> u64 {
        self.inner.read().map(|g| g.generation).unwrap_or(0)
    }

    pub fn clear(&self) {
        if let Ok(mut g) = self.inner.write() {
            let next_gen = g.generation.wrapping_add(1);
            *g = RepoCacheInner { generation: next_gen, ..RepoCacheInner::default() };
        }
    }

    /// Purges mutable ref-bound entries (trees, file indexes, project meta) for one project
    /// while preserving content-addressed immutable Git blobs keyed by blob SHA.
    pub fn invalidate_project(&self, origin: &str, project_id: u64) {
        let Ok(mut g) = self.inner.write() else { return; };
        g.trees.retain(|k, _| !(k.0 == origin && k.1 == project_id));
        g.tree_order.retain(|k| !(k.0 == origin && k.1 == project_id));
        g.indexes.retain(|k, _| !(k.0 == origin && k.1 == project_id));
        g.index_order.retain(|k| !(k.0 == origin && k.1 == project_id));
        g.details.retain(|k, _| !(k.0 == origin && k.1 == project_id));
        g.detail_order.retain(|k| !(k.0 == origin && k.1 == project_id));
    }

    pub fn get_blob(&self, origin: &str, project_id: u64, sha: &str) -> Option<RepoBlob> {
        let key = (origin.to_string(), project_id, sha.to_string());
        let mut g = self.inner.write().ok()?;
        let blob = g.blobs.get(&key).map(|(b, _)| b.clone())?;
        touch(&mut g.blob_order, key);
        Some(blob)
    }

    pub fn insert_blob(&self, expected_gen: u64, origin: &str, project_id: u64, sha: &str, blob: RepoBlob) {
        let Ok(mut g) = self.inner.write() else { return; };
        if g.generation != expected_gen { return; }
        let key = (origin.to_string(), project_id, sha.to_string());
        let sz = blob.approx_bytes();
        if let Some((_, old)) = g.blobs.insert(key.clone(), (blob, sz)) {
            g.blob_bytes = g.blob_bytes.saturating_sub(old);
        }
        touch(&mut g.blob_order, key);
        g.blob_bytes = g.blob_bytes.saturating_add(sz);
        while g.blobs.len() > MAX_BLOBS || g.blob_bytes > MAX_BLOB_BYTES {
            let Some(oldest) = g.blob_order.pop_front() else { break; };
            if let Some((_, evicted)) = g.blobs.remove(&oldest) {
                g.blob_bytes = g.blob_bytes.saturating_sub(evicted);
            }
        }
    }

    pub fn get_tree(&self, origin: &str, project_id: u64, git_ref: &str, path: &str) -> Option<CachedTree> {
        let mut g = self.inner.write().ok()?;
        let g = &mut *g;
        let key = (origin.to_string(), project_id, git_ref.to_string(), path.to_string());
        get_with_ttl(&mut g.trees, &mut g.tree_order, key, MUTABLE_CACHE_TTL)
    }

    pub fn insert_tree(&self, expected_gen: u64, origin: &str, project_id: u64, git_ref: &str, path: &str, tree: CachedTree) {
        let Ok(mut g) = self.inner.write() else { return; };
        if g.generation != expected_gen { return; }
        let g = &mut *g;
        let key = (origin.to_string(), project_id, git_ref.to_string(), path.to_string());
        insert_bounded(&mut g.trees, &mut g.tree_order, key, (tree, Instant::now()), MAX_TREES);
    }

    pub fn get_index(&self, origin: &str, project_id: u64, git_ref: &str) -> Option<(Vec<RepoTreeEntry>, bool)> {
        let mut g = self.inner.write().ok()?;
        let g = &mut *g;
        let key = (origin.to_string(), project_id, git_ref.to_string());
        get_with_ttl(&mut g.indexes, &mut g.index_order, key, MUTABLE_CACHE_TTL)
    }

    pub fn insert_index(&self, expected_gen: u64, origin: &str, project_id: u64, git_ref: &str, items: Vec<RepoTreeEntry>, truncated: bool) {
        let Ok(mut g) = self.inner.write() else { return; };
        if g.generation != expected_gen { return; }
        let g = &mut *g;
        let key = (origin.to_string(), project_id, git_ref.to_string());
        insert_bounded(&mut g.indexes, &mut g.index_order, key, ((items, truncated), Instant::now()), MAX_INDEXES);
    }

    pub fn get_meta(&self, origin: &str, project_id: u64) -> Option<CachedProjectMeta> {
        let mut g = self.inner.write().ok()?;
        let g = &mut *g;
        let key = (origin.to_string(), project_id);
        get_with_ttl(&mut g.details, &mut g.detail_order, key, MUTABLE_CACHE_TTL)
    }

    pub fn insert_meta(&self, expected_gen: u64, origin: &str, project_id: u64, meta: CachedProjectMeta) {
        let Ok(mut g) = self.inner.write() else { return; };
        if g.generation != expected_gen { return; }
        let g = &mut *g;
        let key = (origin.to_string(), project_id);
        insert_bounded(&mut g.details, &mut g.detail_order, key, (meta, Instant::now()), MAX_DETAILS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gitlab::RepoBlobKind;

    #[test]
    fn blob_cache_hits_and_invalidate_project_keeps_immutable_blobs() {
        let cache = RepoCache::new();
        let gen1 = cache.generation();
        let blob = RepoBlob { sha: Some("deadbeef".into()), size_bytes: 5, kind: RepoBlobKind::Text("hello".into()) };
        cache.insert_blob(gen1, "https://gl.test", 7, "deadbeef", blob.clone());
        cache.insert_tree(gen1, "https://gl.test", 7, "main", "", CachedTree {
            entries: Vec::new(), commits_hydrated: true, server_supports_commits: true,
        });
        cache.insert_index(gen1, "https://gl.test", 7, "main", Vec::new(), false);
        cache.invalidate_project("https://gl.test", 7);
        assert!(cache.get_tree("https://gl.test", 7, "main", "").is_none());
        assert!(cache.get_index("https://gl.test", 7, "main").is_none());
        assert!(cache.get_blob("https://gl.test", 7, "deadbeef").is_some());

        cache.clear();
        assert!(cache.get_blob("https://gl.test", 7, "deadbeef").is_none());
        cache.insert_blob(gen1, "https://gl.test", 7, "deadbeef", blob);
        assert!(cache.get_blob("https://gl.test", 7, "deadbeef").is_none());
    }
}
