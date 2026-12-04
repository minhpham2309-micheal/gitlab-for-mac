//! Lazy-loading tree data model & keyboard state for [`super::tree::GlTree`].
//!
//! Unloaded branches (`is_branch && children.is_empty()`) emit `NeedsLoad` on
//! expand, and [`GlTreeState::set_children`] updates children while preserving
//! `selected_id` across async fetches.

use gpui_kit::SharedString;

/// Single hierarchical node in [`GlTreeState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlTreeNode {
    pub id: SharedString,
    pub label: SharedString,
    pub is_branch: bool,
    pub expanded: bool,
    pub loading: bool,
    pub icon: Option<SharedString>,
    pub file_path: Option<SharedString>,
    pub avatar_label: Option<SharedString>,
    pub description: Option<SharedString>,
    pub children: Vec<GlTreeNode>,
}

impl GlTreeNode {
    pub fn leaf(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(), label: label.into(), is_branch: false, expanded: false, loading: false,
            icon: None, file_path: None, avatar_label: None, description: None, children: Vec::new(),
        }
    }
    pub fn branch(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self { is_branch: true, ..Self::leaf(id, label) }
    }
    pub fn icon(mut self, name: impl Into<SharedString>) -> Self { self.icon = Some(name.into()); self }
    pub fn file_path(mut self, p: impl Into<SharedString>) -> Self { self.file_path = Some(p.into()); self }
    pub fn avatar_label(mut self, name: impl Into<SharedString>) -> Self { self.avatar_label = Some(name.into()); self }
    pub fn description(mut self, d: impl Into<SharedString>) -> Self { self.description = Some(d.into()); self }
    pub fn expanded(mut self, e: bool) -> Self { self.expanded = e; self }
    pub fn loading(mut self, l: bool) -> Self { self.loading = l; self }
    pub fn children(mut self, c: Vec<GlTreeNode>) -> Self { self.children = c; self }
}

/// Flattened visible row emitted for `uniform_list` virtualization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlTreeFlatRow {
    pub id: SharedString,
    pub parent_id: Option<SharedString>,
    pub label: SharedString,
    pub depth: usize,
    pub is_branch: bool,
    pub expanded: bool,
    pub loading: bool,
    pub icon: Option<SharedString>,
    pub file_path: Option<SharedString>,
    pub avatar_label: Option<SharedString>,
    pub description: Option<SharedString>,
}

/// Action returned when expanding/collapsing a branch node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlTreeExpandAction {
    Expanded(SharedString),
    Collapsed(SharedString),
    /// Branch is unloaded (`is_branch && children.is_empty()`): caller should fetch children async.
    NeedsLoad(SharedString),
    NotABranch,
}

/// Outcome of keyboard navigation inside [`GlTreeState::handle_key`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GlTreeKeyOutcome {
    Selected(SharedString),
    Expand(GlTreeExpandAction),
}

/// Stateful tree model preserving selection across async lazy-load updates.
#[derive(Debug, Clone, Default)]
pub struct GlTreeState {
    pub nodes: Vec<GlTreeNode>,
    pub selected_id: Option<SharedString>,
}

impl GlTreeState {
    pub fn new(nodes: Vec<GlTreeNode>) -> Self { Self { nodes, selected_id: None } }
    pub fn select(&mut self, id: impl Into<SharedString>) { self.selected_id = Some(id.into()); }
    pub fn selected_id(&self) -> Option<&SharedString> { self.selected_id.as_ref() }

    pub fn flatten_visible(&self) -> Vec<GlTreeFlatRow> {
        let mut out = Vec::new();
        walk_visible(&self.nodes, None, 0, &mut out);
        out
    }

    /// Replace children of `parent_id` after async fetch while preserving `selected_id`.
    pub fn set_children(&mut self, parent_id: &str, children: Vec<GlTreeNode>) -> bool {
        let Some(node) = find_node_mut(&mut self.nodes, parent_id) else { return false; };
        node.is_branch = true;
        node.loading = false;
        node.expanded = true;
        node.children = children;
        true
    }

    pub fn set_loading(&mut self, id: &str, loading: bool) -> bool {
        let Some(node) = find_node_mut(&mut self.nodes, id) else { return false; };
        node.loading = loading;
        true
    }

    /// Toggle expansion of a branch; emits [`GlTreeExpandAction::NeedsLoad`] if unloaded.
    pub fn toggle_expand(&mut self, id: &str) -> GlTreeExpandAction {
        let Some(node) = find_node_mut(&mut self.nodes, id) else { return GlTreeExpandAction::NotABranch; };
        if !node.is_branch { return GlTreeExpandAction::NotABranch; }
        let nid = node.id.clone();
        if node.expanded {
            node.expanded = false;
            return GlTreeExpandAction::Collapsed(nid);
        }
        node.expanded = true;
        if node.children.is_empty() {
            node.loading = true;
            GlTreeExpandAction::NeedsLoad(nid)
        } else {
            GlTreeExpandAction::Expanded(nid)
        }
    }

    /// Handle arrow keys, Home, End, and Enter keyboard navigation.
    pub fn handle_key(&mut self, key: &str) -> Option<GlTreeKeyOutcome> {
        let rows = self.flatten_visible();
        if rows.is_empty() { return None; }
        let cur_ix = self.selected_id.as_ref().and_then(|sid| rows.iter().position(|r| &r.id == sid)).unwrap_or(0);
        let pick = |this: &mut Self, ix: usize| {
            let id = rows[ix].id.clone();
            this.selected_id = Some(id.clone());
            Some(GlTreeKeyOutcome::Selected(id))
        };
        match key {
            "down" | "arrowdown" => pick(self, (cur_ix + 1).min(rows.len() - 1)),
            "up" | "arrowup" => pick(self, cur_ix.saturating_sub(1)),
            "home" => pick(self, 0),
            "end" => pick(self, rows.len() - 1),
            "right" | "arrowright" | "enter" => {
                let row = &rows[cur_ix];
                if row.is_branch && !row.expanded {
                    Some(GlTreeKeyOutcome::Expand(self.toggle_expand(&row.id.clone())))
                } else if row.is_branch && row.expanded && cur_ix + 1 < rows.len() {
                    pick(self, cur_ix + 1)
                } else {
                    Some(GlTreeKeyOutcome::Selected(row.id.clone()))
                }
            }
            "left" | "arrowleft" => {
                let row = &rows[cur_ix];
                if row.is_branch && row.expanded {
                    Some(GlTreeKeyOutcome::Expand(self.toggle_expand(&row.id.clone())))
                } else if let Some(parent) = &row.parent_id {
                    self.selected_id = Some(parent.clone());
                    Some(GlTreeKeyOutcome::Selected(parent.clone()))
                } else {
                    None
                }
            }
            _ => None,
        }
    }
}

fn walk_visible(nodes: &[GlTreeNode], parent: Option<&SharedString>, depth: usize, out: &mut Vec<GlTreeFlatRow>) {
    for n in nodes {
        out.push(GlTreeFlatRow {
            id: n.id.clone(), parent_id: parent.cloned(), label: n.label.clone(), depth,
            is_branch: n.is_branch, expanded: n.expanded, loading: n.loading,
            icon: n.icon.clone(), file_path: n.file_path.clone(),
            avatar_label: n.avatar_label.clone(), description: n.description.clone(),
        });
        if n.is_branch && n.expanded && !n.children.is_empty() {
            walk_visible(&n.children, Some(&n.id), depth + 1, out);
        }
    }
}

fn find_node_mut<'a>(nodes: &'a mut [GlTreeNode], id: &str) -> Option<&'a mut GlTreeNode> {
    for n in nodes {
        if n.id.as_ref() == id { return Some(n); }
        if let Some(found) = find_node_mut(&mut n.children, id) { return Some(found); }
    }
    None
}
