use gpui_kit::{
    base::animation::EffectTransition,
    div, img, px, AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ObjectFit,
    ParentElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Window,
};

use super::assets::{bloom_bottom_image, bloom_side_image};
use super::pajamas::motion::{DurationToken, PajamasEasing};

/// GitLab Studio `@media (min-width: 992px)` threshold for `bloom-side`.
pub const BLOOM_MIN_VIEWPORT_WIDTH: f32 = 992.0;
pub const BLOOM_SIDE_WIDTH: f32 = 350.0;
pub const BLOOM_SIDE_HEIGHT: f32 = 600.0;
pub const BLOOM_BOTTOM_WIDTH: f32 = 1200.0;
pub const BLOOM_BOTTOM_HEIGHT: f32 = 400.0;
/// GitLab Studio `background-position: bottom right -300px`.
pub const BLOOM_BOTTOM_RIGHT_OFFSET: f32 = -300.0;
/// GitLab Studio `transition: opacity 0.6s ease-in-out` aligned with [`DurationToken::Complex`].
pub const BLOOM_TRANSITION_MS: u64 = 600;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BloomTargets {
    pub side_opacity: f32,
    pub bottom_opacity: f32,
}

/// Computes target opacities matching GitLab Studio's `.with-bloom` and
/// `.with-bloom.ai-panel-is-open` CSS rules 1:1.
pub fn bloom_targets(viewport_width: f32, right_panel_open: bool) -> BloomTargets {
    if right_panel_open {
        BloomTargets { side_opacity: 0.0, bottom_opacity: 1.0 }
    } else if viewport_width >= BLOOM_MIN_VIEWPORT_WIDTH {
        BloomTargets { side_opacity: 1.0, bottom_opacity: 0.0 }
    } else {
        BloomTargets { side_opacity: 0.0, bottom_opacity: 0.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BloomAnimState {
    from_side: f32,
    to_side: f32,
    from_bottom: f32,
    to_bottom: f32,
    generation: u64,
}

impl BloomAnimState {
    fn settled(t: BloomTargets) -> Self {
        Self {
            from_side: t.side_opacity,
            to_side: t.side_opacity,
            from_bottom: t.bottom_opacity,
            to_bottom: t.bottom_opacity,
            generation: 0,
        }
    }

    fn advance(&mut self, t: BloomTargets, reduce_motion: bool) {
        if self.to_side == t.side_opacity && self.to_bottom == t.bottom_opacity {
            return;
        }
        (self.from_side, self.from_bottom) = if reduce_motion {
            (t.side_opacity, t.bottom_opacity)
        } else {
            (self.to_side, self.to_bottom)
        };
        (self.to_side, self.to_bottom) = (t.side_opacity, t.bottom_opacity);
        self.generation = self.generation.wrapping_add(1);
    }
}

fn fade_layer(
    el: gpui_kit::Div,
    anim_prefix: &'static str,
    from: f32,
    to: f32,
    generation: u64,
) -> Option<AnyElement> {
    if from <= 0.0 && to <= 0.0 {
        return None;
    }
    if (from - to).abs() < f32::EPSILON {
        return Some(el.opacity(to).into_any_element());
    }
    let id = ElementId::NamedInteger(anim_prefix.into(), generation);
    let animated = EffectTransition::new(DurationToken::Complex.duration())
        .ease(|t| PajamasEasing::EaseInOut.sample(t))
        .fade(from, to)
        .apply(el, id);
    Some(animated.into_any_element())
}

/// Renders the fixed non-interactive GitLab Studio bloom backdrop (`body::before`
/// + `body::after`) behind the transparent application chrome.
pub fn render_studio_bloom_backdrop(
    right_panel_open: bool,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let viewport_w: f32 = window.viewport_size().width.into();
    let targets = bloom_targets(viewport_w, right_panel_open);
    let reduce_motion = cx.reduce_motion();

    let handle = window.use_keyed_state("studio-bloom-anim", cx, |_, _| {
        BloomAnimState::settled(targets)
    });
    let current = *handle.read(cx);
    if current.to_side != targets.side_opacity || current.to_bottom != targets.bottom_opacity {
        handle.update(cx, |s, _| s.advance(targets, reduce_motion));
    }
    let anim = *handle.read(cx);

    let side = fade_layer(
        div().absolute().top_0().right_0().w(px(BLOOM_SIDE_WIDTH)).h(px(BLOOM_SIDE_HEIGHT))
            .child(div().id("studio-bloom-side").size_full().child(img(bloom_side_image()).size_full().object_fit(ObjectFit::Fill)).test_support()),
        "studio-bloom-side-fade", anim.from_side, anim.to_side, anim.generation,
    );

    let bottom = fade_layer(
        div().absolute().bottom_0().right(px(BLOOM_BOTTOM_RIGHT_OFFSET)).w(px(BLOOM_BOTTOM_WIDTH)).h(px(BLOOM_BOTTOM_HEIGHT))
            .child(div().id("studio-bloom-bottom").size_full().child(img(bloom_bottom_image()).size_full().object_fit(ObjectFit::Fill)).test_support()),
        "studio-bloom-bottom-fade", anim.from_bottom, anim.to_bottom, anim.generation,
    );

    div().id("studio-bloom-layer").absolute().inset_0().overflow_hidden()
        .children(side).children(bottom).test_support()
}

/// Renders the centered ambient bottom bloom behind the sign-in screen.
pub fn render_login_bloom_backdrop() -> impl IntoElement {
    div().id("login-bloom-layer").absolute().inset_0().overflow_hidden().flex().items_end().justify_center()
        .child(
            div().id("login-bloom-bottom").flex_shrink_0().w(px(BLOOM_BOTTOM_WIDTH)).h(px(BLOOM_BOTTOM_HEIGHT))
                .child(img(bloom_bottom_image()).size_full().object_fit(ObjectFit::Fill)).test_support(),
        )
        .test_support()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit::AssetSource as _;

    use super::*;
    use crate::gpui_app::assets::{GlabAssets, BLOOM_BOTTOM_ASSET, BLOOM_SIDE_ASSET};

    #[test]
    fn bloom_targets_follow_gitlab_studio_media_and_panel_rules() {
        assert_eq!(bloom_targets(1440.0, false), BloomTargets { side_opacity: 1.0, bottom_opacity: 0.0 });
        assert_eq!(bloom_targets(BLOOM_MIN_VIEWPORT_WIDTH, false), BloomTargets { side_opacity: 1.0, bottom_opacity: 0.0 });
        assert_eq!(bloom_targets(991.0, false), BloomTargets { side_opacity: 0.0, bottom_opacity: 0.0 });
        assert_eq!(bloom_targets(1440.0, true), BloomTargets { side_opacity: 0.0, bottom_opacity: 1.0 });
        assert_eq!(bloom_targets(800.0, true), BloomTargets { side_opacity: 0.0, bottom_opacity: 1.0 });
    }

    #[test]
    fn bloom_anim_state_crossfades_and_honors_reduced_motion() {
        let mut st = BloomAnimState::settled(bloom_targets(1440.0, false));
        st.advance(bloom_targets(1440.0, true), false);
        assert_eq!((st.from_side, st.to_side, st.from_bottom, st.to_bottom, st.generation), (1.0, 0.0, 0.0, 1.0, 1));
        st.advance(bloom_targets(1440.0, false), true);
        assert_eq!((st.from_side, st.to_side, st.from_bottom, st.to_bottom, st.generation), (1.0, 1.0, 0.0, 0.0, 2));
    }

    #[test]
    fn bundled_bloom_png_assets_are_loaded_and_valid_pngs() {
        let side = GlabAssets.load(BLOOM_SIDE_ASSET).unwrap().expect("side bloom bytes");
        let bottom = GlabAssets.load(BLOOM_BOTTOM_ASSET).unwrap().expect("bottom bloom bytes");
        assert!(side.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(bottom.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert!(Arc::ptr_eq(&bloom_side_image(), &bloom_side_image()));
        assert!(Arc::ptr_eq(&bloom_bottom_image(), &bloom_bottom_image()));
    }
}
