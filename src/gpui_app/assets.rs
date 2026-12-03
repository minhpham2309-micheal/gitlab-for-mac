use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

use gpui_kit::{AssetSource, Image, ImageFormat, Result, SharedString};

pub struct GlabAssets;

pub const BLOOM_SIDE_ASSET: &str = "blooms/bloom-side.png";
pub const BLOOM_BOTTOM_ASSET: &str = "blooms/bloom-bottom.png";

const BLOOM_SIDE_PNG: &[u8] = include_bytes!(
    "../../assets/blooms/bloom-side-a17ad5187e2a6699d57babcd08a1eb502866d773d2d631cc01a47e47e1023b19.png"
);
const BLOOM_BOTTOM_PNG: &[u8] = include_bytes!(
    "../../assets/blooms/bloom-bottom-0767bcecbbfc2dffc3ed95fe12b689d298c7e0845e609c9538b68de5ebf38c80.png"
);

const CUSTOM_ASSETS: &[(&str, &[u8])] = &[
    ("icons/glab-tanuki.svg", include_bytes!("../../assets/icons/glab-tanuki.svg")),
    ("icons/glab-status-success.svg", include_bytes!("../../assets/icons/glab-status-success.svg")),
    ("icons/glab-status-failed.svg", include_bytes!("../../assets/icons/glab-status-failed.svg")),
    ("icons/glab-status-running.svg", include_bytes!("../../assets/icons/glab-status-running.svg")),
    ("icons/glab-status-canceled.svg", include_bytes!("../../assets/icons/glab-status-canceled.svg")),
    ("icons/glab-status-manual.svg", include_bytes!("../../assets/icons/glab-status-manual.svg")),
    ("icons/glab-status-pending.svg", include_bytes!("../../assets/icons/glab-status-pending.svg")),
    ("icons/glab-status-skipped.svg", include_bytes!("../../assets/icons/glab-status-skipped.svg")),
    ("icons/glab-mr.svg", include_bytes!("../../assets/icons/glab-mr.svg")),
    ("icons/glab-issue.svg", include_bytes!("../../assets/icons/glab-issue.svg")),
    ("icons/glab-todo.svg", include_bytes!("../../assets/icons/glab-todo.svg")),
    ("icons/glab-branch.svg", include_bytes!("../../assets/icons/glab-branch.svg")),
    ("icons/glab-tag.svg", include_bytes!("../../assets/icons/glab-tag.svg")),
    ("icons/glab-download.svg", include_bytes!("../../assets/icons/glab-download.svg")),
    ("icons/glab-remove.svg", include_bytes!("../../assets/icons/glab-remove.svg")),
    ("icons/glab-rocket.svg", include_bytes!("../../assets/icons/glab-rocket.svg")),
    ("icons/glab-terminal.svg", include_bytes!("../../assets/icons/glab-terminal.svg")),
    ("icons/glab-search.svg", include_bytes!("../../assets/icons/glab-search.svg")),
    ("icons/glab-settings.svg", include_bytes!("../../assets/icons/glab-settings.svg")),
    (BLOOM_SIDE_ASSET, BLOOM_SIDE_PNG),
    (BLOOM_BOTTOM_ASSET, BLOOM_BOTTOM_PNG),
];

pub fn bloom_side_image() -> Arc<Image> {
    static IMG: OnceLock<Arc<Image>> = OnceLock::new();
    IMG.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, BLOOM_SIDE_PNG.to_vec())))
        .clone()
}

pub fn bloom_bottom_image() -> Arc<Image> {
    static IMG: OnceLock<Arc<Image>> = OnceLock::new();
    IMG.get_or_init(|| Arc::new(Image::from_bytes(ImageFormat::Png, BLOOM_BOTTOM_PNG.to_vec())))
        .clone()
}

impl AssetSource for GlabAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, bytes)) = CUSTOM_ASSETS.iter().find(|(p, _)| *p == path) {
            return Ok(Some(Cow::Borrowed(*bytes)));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items = gpui_kit::assets::Assets.list(path)?;
        for (asset_path, _) in CUSTOM_ASSETS {
            if asset_path.starts_with(path) {
                items.push(SharedString::from(*asset_path));
            }
        }
        Ok(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_pajamas_icons_load_valid_svg() {
        for path in ["icons/glab-download.svg", "icons/glab-remove.svg", "icons/glab-rocket.svg"] {
            let bytes = GlabAssets.load(path).expect("asset load").expect("asset present");
            let text = std::str::from_utf8(&bytes).expect("utf8 svg");
            assert!(text.contains("<svg") && text.contains("currentColor"), "invalid svg at {path}");
        }
    }
}
