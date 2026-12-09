//! State and selection model for Pajamas `GlCollapsibleListbox` (Combobox).

use gpui_kit::SharedString;

use crate::gpui_app::pajamas::a11y::{RovingFocusGroup, RovingMove, RovingOrientation};

/// Single option item in [`GlListboxState`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlListboxItem {
    pub value: SharedString,
    pub text: SharedString,
    pub secondary_text: Option<SharedString>,
    pub icon: Option<SharedString>,
    pub avatar_label: Option<SharedString>,
    pub disabled: bool,
}

impl GlListboxItem {
    pub fn new(value: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        Self { value: value.into(), text: text.into(), secondary_text: None, icon: None, avatar_label: None, disabled: false }
    }
    pub fn secondary_text(mut self, s: impl Into<SharedString>) -> Self { self.secondary_text = Some(s.into()); self }
    pub fn icon(mut self, name: impl Into<SharedString>) -> Self { self.icon = Some(name.into()); self }
    pub fn avatar_label(mut self, name: impl Into<SharedString>) -> Self { self.avatar_label = Some(name.into()); self }
    pub fn disabled(mut self, d: bool) -> Self { self.disabled = d; self }
}

/// Optional named group of listbox items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlListboxGroup {
    pub label: Option<SharedString>,
    pub options: Vec<GlListboxItem>,
}

impl GlListboxGroup {
    pub fn flat(options: Vec<GlListboxItem>) -> Self { Self { label: None, options } }
    pub fn named(label: impl Into<SharedString>, options: Vec<GlListboxItem>) -> Self {
        Self { label: Some(label.into()), options }
    }
}

/// Single-select and multi-select listbox state with search filtering and disabled-skipping keyboard nav.
#[derive(Debug, Clone)]
pub struct GlListboxState {
    pub groups: Vec<GlListboxGroup>,
    pub selected: Vec<SharedString>,
    pub multiple: bool,
    pub search_query: String,
    pub highlighted_index: usize,
    pub open: bool,
    pub loading: bool,
    pub has_more: bool,
}

impl GlListboxState {
    pub fn single(items: Vec<GlListboxItem>) -> Self { Self::from_groups(vec![GlListboxGroup::flat(items)], false) }
    pub fn multiple(items: Vec<GlListboxItem>) -> Self { Self::from_groups(vec![GlListboxGroup::flat(items)], true) }

    pub fn from_groups(groups: Vec<GlListboxGroup>, multiple: bool) -> Self {
        let mut st = Self {
            groups, selected: Vec::new(), multiple, search_query: String::new(),
            highlighted_index: 0, open: false, loading: false, has_more: false,
        };
        st.highlighted_index = st.first_enabled_index().unwrap_or(0);
        st
    }

    fn first_enabled_index(&self) -> Option<usize> {
        self.filtered_flat().iter().position(|it| !it.disabled)
    }

    pub fn is_selected(&self, value: &str) -> bool {
        self.selected.iter().any(|v| v.as_ref() == value)
    }

    pub fn set_search_query(&mut self, query: impl Into<String>) {
        self.search_query = query.into();
        self.highlighted_index = self.first_enabled_index().unwrap_or(0);
    }

    /// Return groups filtered by `search_query` (case-insensitive substring over text/secondary/value).
    pub fn filtered_groups(&self) -> Vec<GlListboxGroup> {
        let q = self.search_query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return self.groups.clone();
        }
        self.groups
            .iter()
            .filter_map(|g| {
                let opts: Vec<GlListboxItem> = g
                    .options
                    .iter()
                    .filter(|it| {
                        it.text.to_ascii_lowercase().contains(&q)
                            || it.value.to_ascii_lowercase().contains(&q)
                            || it.secondary_text.as_ref().is_some_and(|s| s.to_ascii_lowercase().contains(&q))
                    })
                    .cloned()
                    .collect();
                if opts.is_empty() { None } else { Some(GlListboxGroup { label: g.label.clone(), options: opts }) }
            })
            .collect()
    }

    /// Flat list of filtered enabled+disabled options for keyboard indexing.
    pub fn filtered_flat(&self) -> Vec<GlListboxItem> {
        self.filtered_groups().into_iter().flat_map(|g| g.options).collect()
    }

    /// Toggle or select an option value; returns `true` when dropdown should close (single-select).
    pub fn toggle_value(&mut self, value: &str) -> bool {
        let is_disabled = self.groups.iter().flat_map(|g| &g.options).any(|i| i.value.as_ref() == value && i.disabled);
        if is_disabled {
            return false;
        }
        if self.multiple {
            if let Some(pos) = self.selected.iter().position(|v| v.as_ref() == value) {
                self.selected.remove(pos);
            } else {
                self.selected.push(SharedString::from(value.to_string()));
            }
            false
        } else {
            self.selected.clear();
            self.selected.push(SharedString::from(value.to_string()));
            self.open = false;
            true
        }
    }

    /// Select all non-disabled items matching the current filter (multi-select only).
    pub fn select_all(&mut self) {
        if !self.multiple {
            return;
        }
        for item in self.filtered_flat() {
            if !item.disabled && !self.is_selected(&item.value) {
                self.selected.push(item.value);
            }
        }
    }

    /// Clear all selected values.
    pub fn clear_all(&mut self) { self.selected.clear(); }

    /// Move keyboard highlight skipping disabled items (`ArrowUp`/`ArrowDown`/`Home`/`End`) or confirm (`Enter`/`Space`).
    pub fn handle_key(&mut self, key: &str) -> Option<SharedString> {
        let flat = self.filtered_flat();
        if flat.is_empty() {
            return None;
        }
        let mv = match key {
            "down" | "arrowdown" => Some(RovingMove::Next),
            "up" | "arrowup" => Some(RovingMove::Prev),
            "home" => Some(RovingMove::First),
            "end" => Some(RovingMove::Last),
            _ => None,
        };
        if let Some(mv) = mv {
            let roving = RovingFocusGroup::new(RovingOrientation::Vertical);
            if let Some(next) = roving.next_index(self.highlighted_index, flat.len(), mv, |i| flat[i].disabled) {
                self.highlighted_index = next;
            }
            return None;
        }
        if matches!(key, "enter" | "space") {
            let item = flat.get(self.highlighted_index).filter(|it| !it.disabled)?;
            let val = item.value.clone();
            self.toggle_value(&val);
            return Some(val);
        }
        None
    }

    /// Human-readable trigger summary (`placeholder`, single selected text, or `"N selected"`).
    pub fn trigger_summary(&self, placeholder: &str) -> SharedString {
        if self.selected.is_empty() {
            return SharedString::from(placeholder.to_string());
        }
        if self.selected.len() == 1 {
            let v = &self.selected[0];
            if let Some(it) = self.groups.iter().flat_map(|g| &g.options).find(|i| &i.value == v) {
                return it.text.clone();
            }
            return v.clone();
        }
        format!("{} selected", self.selected.len()).into()
    }
}
