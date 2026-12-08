//! Token-driven user & entity avatars powered by Pajamas `avatar.fallback.*` & `avatar.border.*`.

use gpui_kit::{
    base::StyledExt as _, div, img, px, App, Hsla, IntoElement, ObjectFit, ParentElement as _,
    Pixels, Styled as _, StyledImage as _,
};

use crate::gitlab::GitLab;
use crate::gpui_app::pajamas::foundations::BorderRadius;
use crate::gpui_app::pajamas::tokens::{
    require_token_color, token_keys as k, ActivePajamasTokens as _,
};

use super::image_cache::ImageCache;

const FALLBACK_SLOTS: [(&str, &str); 6] = [
    (k::AVATAR_FALLBACK_BACKGROUND_COLOR_BLUE, k::AVATAR_FALLBACK_TEXT_COLOR_BLUE),
    (k::AVATAR_FALLBACK_BACKGROUND_COLOR_GREEN, k::AVATAR_FALLBACK_TEXT_COLOR_GREEN),
    (k::AVATAR_FALLBACK_BACKGROUND_COLOR_NEUTRAL, k::AVATAR_FALLBACK_TEXT_COLOR_NEUTRAL),
    (k::AVATAR_FALLBACK_BACKGROUND_COLOR_ORANGE, k::AVATAR_FALLBACK_TEXT_COLOR_ORANGE),
    (k::AVATAR_FALLBACK_BACKGROUND_COLOR_PURPLE, k::AVATAR_FALLBACK_TEXT_COLOR_PURPLE),
    (k::AVATAR_FALLBACK_BACKGROUND_COLOR_RED, k::AVATAR_FALLBACK_TEXT_COLOR_RED),
];

pub(crate) fn initial_char(name: &str) -> String {
    name.trim_start_matches('@')
        .chars()
        .next()
        .unwrap_or('G')
        .to_ascii_uppercase()
        .to_string()
}

/// Deterministic Pajamas `avatar.fallback.*` background & foreground pair for `name`.
pub fn entity_tint(name: &str, dark: bool) -> (Hsla, Hsla) {
    let hash = name.bytes().fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
    let (bg_k, fg_k) = FALLBACK_SLOTS[hash % FALLBACK_SLOTS.len()];
    (require_token_color(bg_k, dark), require_token_color(fg_k, dark))
}

/// Pajamas rectangular avatar corner radius (`4px` for `16/24/32px`, `8px` for `48/64/96px`).
pub fn rect_avatar_radius(size_px: Pixels) -> Pixels {
    if f32::from(size_px) >= 48.0 {
        BorderRadius::Lg.px()
    } else {
        BorderRadius::Md.px()
    }
}

fn fetch_cached(
    avatar_url: Option<&str>,
    client: Option<&GitLab>,
    cx: &mut App,
) -> Option<std::sync::Arc<gpui_kit::Image>> {
    avatar_url.filter(|u| !u.trim().is_empty()).and_then(|url| {
        let cache = cx.try_global::<ImageCache>().cloned()?;
        let client = client?;
        cache.get_or_fetch(client, url, None, cx)
    })
}

fn inner_frame_size(outer_px: Pixels) -> Pixels {
    px((f32::from(outer_px) - 2.0).max(1.0))
}

fn inner_corner_radius(outer_radius: Pixels) -> Pixels {
    px((f32::from(outer_radius) - 1.0).max(0.0))
}

fn render_avatar_frame(
    avatar_url: Option<&str>,
    fallback_name: &str,
    size_px: Pixels,
    rect: bool,
    client: Option<&GitLab>,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let cached = fetch_cached(avatar_url, client, cx);
    let dark = cx.pajamas_is_dark();
    let border = require_token_color(k::AVATAR_BORDER_COLOR_DEFAULT, dark);
    let rect_radius = rect.then(|| rect_avatar_radius(size_px));

    let frame = div()
        .size(size_px)
        .border_1()
        .border_color(border)
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center();
    let frame = match rect_radius {
        Some(radius) => frame.rounded(radius),
        None => frame.rounded_full(),
    };

    if let Some(image) = cached {
        let picture = img(image).size(inner_frame_size(size_px)).object_fit(ObjectFit::Cover);
        let picture = match rect_radius {
            Some(radius) => picture.rounded(inner_corner_radius(radius)),
            None => picture.rounded_full(),
        };
        frame.child(picture)
    } else {
        let (bg, fg) = entity_tint(fallback_name, dark);
        let (scale, min_px, max_px) = if rect { (0.46, 11.0, 20.0) } else { (0.42, 10.0, 18.0) };
        let font_sz = px((f32::from(size_px) * scale).clamp(min_px, max_px));
        frame
            .bg(bg)
            .text_color(fg)
            .text_size(font_sz)
            .font_semibold()
            .child(initial_char(fallback_name))
    }
}

/// Circular avatar for people (GitLab users, authors, assignees, reviewers).
pub fn render_avatar(
    avatar_url: Option<&str>,
    fallback_name: &str,
    size_px: Pixels,
    client: Option<&GitLab>,
    cx: &mut App,
) -> impl IntoElement + use<> {
    render_avatar_frame(avatar_url, fallback_name, size_px, false, client, cx)
}

/// Rounded-square identicon avatar for GitLab Projects and Groups (`4px` / `8px` Pajamas radii).
pub fn render_entity_avatar(
    avatar_url: Option<&str>,
    fallback_name: &str,
    size_px: Pixels,
    client: Option<&GitLab>,
    cx: &mut App,
) -> impl IntoElement + use<> {
    render_avatar_frame(avatar_url, fallback_name, size_px, true, client, cx)
}

/// Small avatar diameter (`24px` matching Pajamas `GlAvatarSize::Px24`).
pub fn avatar_size_sm() -> Pixels {
    px(24.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bordered_avatar_inner_geometry_and_pajamas_rect_radii_hold() {
        assert_eq!(inner_frame_size(px(48.)), px(46.));
        assert_eq!(inner_frame_size(px(32.)), px(30.));
        assert_eq!(inner_frame_size(px(16.)), px(14.));
        assert_eq!(inner_frame_size(px(2.)), px(1.));
        assert_eq!(inner_corner_radius(px(8.)), px(7.));
        assert_eq!(inner_corner_radius(px(4.)), px(3.));
        assert_eq!(rect_avatar_radius(px(32.)), px(4.));
        assert_eq!(rect_avatar_radius(px(48.)), px(8.));
        assert_eq!(rect_avatar_radius(px(64.)), px(8.));
        assert_eq!(rect_avatar_radius(px(96.)), px(8.));
    }
}
