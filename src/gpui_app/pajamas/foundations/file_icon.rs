//! Multi-color Pajamas file icons (`GlFileIcon`) from `@gitlab/svgs`.
//!
//! Renders strictly via `gpui_kit::img()` (`Resource::Embedded`) so full SVG
//! colors from the material-icon-theme file icon directory are preserved.

use gpui_kit::{
    img, px, ImageSource, Img, ObjectFit, Pixels, Resource, SharedString, Styled as _,
    StyledImage as _,
};

use crate::gpui_app::assets::{
    FILE_EXT_ICONS, FILE_NAME_ICONS, PAJAMAS_FILE_ICON_NAMES, THREE_EXT_ICONS, TWO_EXT_ICONS,
};

fn lookup_pair(table: &[(&'static str, &'static str)], key: &str) -> Option<&'static str> {
    table
        .binary_search_by_key(&key, |(k, _)| *k)
        .ok()
        .map(|idx| table[idx].1)
}

/// Return all 188 sorted file icon IDs bundled from `@gitlab/svgs@3.175.0`.
pub fn all_file_icon_names() -> &'static [&'static str] {
    PAJAMAS_FILE_ICON_NAMES
}

/// Check whether `icon_id` exists in the compiled multi-color file icon set.
pub fn has_file_icon(icon_id: &str) -> bool {
    PAJAMAS_FILE_ICON_NAMES.binary_search(&icon_id).is_ok()
}

/// Resolve a file path or filename to its `@gitlab/svgs` file icon ID.
///
/// Mirrors `@gitlab/svgs/src/file_icon_map.js`:
/// exact filename -> 3-segment ext -> 2-segment ext -> 1-segment ext -> `"document"`.
pub fn resolve_file_icon(path_or_name: &str) -> &'static str {
    let base = path_or_name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(path_or_name);
    let lower = base.to_ascii_lowercase();

    if let Some(icon) = lookup_pair(FILE_NAME_ICONS, &lower)
        && has_file_icon(icon)
    {
        return icon;
    }

    let dots: Vec<usize> = lower.match_indices('.').map(|(i, _)| i).collect();
    let suffix_from_end = |depth: usize| -> Option<&str> {
        if dots.len() >= depth {
            Some(&lower[dots[dots.len() - depth] + 1..])
        } else {
            None
        }
    };

    for (depth, table) in [
        (3usize, THREE_EXT_ICONS),
        (2usize, TWO_EXT_ICONS),
        (1usize, FILE_EXT_ICONS),
    ] {
        if let Some(ext) = suffix_from_end(depth)
            && let Some(icon) = lookup_pair(table, ext)
            && has_file_icon(icon)
        {
            return icon;
        }
    }

    "document"
}

/// Return the embedded `GlabAssets` path for a multi-color file icon ID.
pub fn file_icon_asset_path(icon_id: &str) -> SharedString {
    let resolved = if has_file_icon(icon_id) { icon_id } else { "document" };
    SharedString::from(format!("pajamas/file_icons/{resolved}.svg"))
}

/// Builder for multi-color `@gitlab/svgs` file icons rendered via `img()`.
#[derive(Debug, Clone)]
pub struct GlFileIcon {
    icon_id: SharedString,
    size_px: f32,
}

impl GlFileIcon {
    /// Resolve icon automatically from a file path or filename (e.g. `"Cargo.toml"`).
    pub fn for_path(path_or_name: &str) -> Self {
        Self::by_id(resolve_file_icon(path_or_name))
    }

    /// Construct directly from a known `@gitlab/svgs` file icon ID (e.g. `"rust"`).
    pub fn by_id(icon_id: impl Into<SharedString>) -> Self {
        Self { icon_id: icon_id.into(), size_px: 16.0 }
    }

    pub fn size(mut self, size_px: f32) -> Self {
        self.size_px = size_px;
        self
    }

    pub fn icon_id(&self) -> &str {
        self.icon_id.as_ref()
    }

    pub fn asset_path(&self) -> SharedString {
        file_icon_asset_path(self.icon_id.as_ref())
    }

    /// Build a multi-color GPUI `Img` element backed by `GlabAssets`.
    pub fn build(self) -> Img {
        let size: Pixels = px(self.size_px);
        img(ImageSource::Resource(Resource::Embedded(self.asset_path())))
            .size(size)
            .flex_shrink_0()
            .object_fit(ObjectFit::Contain)
    }
}
