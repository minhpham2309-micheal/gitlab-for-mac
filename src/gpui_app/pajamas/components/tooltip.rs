//! Pajamas `GlTooltip` (`8px` radius, borderless, `py:8 px:12`, `max-w:200`, placement-aware).

use gpui_kit::{
    base::{ElementExt as _, TooltipPositioner},
    component::{kbd::Kbd, tooltip::Tooltip},
    deferred, div, px, AnyElement, AnyView, App, Bounds, ElementId, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, Role, SharedString, StatefulInteractiveElement,
    Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys, ActivePajamasTokens as _};

use super::{child_id, keyed_focus_handle};

fn strong_tooltip_colors(dark: bool) -> (Hsla, Hsla) {
    (
        require_token_color(token_keys::FEEDBACK_STRONG_BACKGROUND_COLOR, dark),
        require_token_color(token_keys::FEEDBACK_STRONG_TEXT_COLOR, dark),
    )
}

/// Pajamas tooltip placement hint (auto-flips when clipped by viewport).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlTooltipPlacement {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

impl GlTooltipPlacement {
    /// Convert to `gpui_kit::base::Placement` for `TooltipPositioner`.
    pub const fn to_gpui_placement(self) -> gpui_kit::base::Placement {
        match self {
            Self::Top => gpui_kit::base::Placement::Top,
            Self::Bottom => gpui_kit::base::Placement::Bottom,
            Self::Left => gpui_kit::base::Placement::Left,
            Self::Right => gpui_kit::base::Placement::Right,
        }
    }
}

/// Pajamas strong-surface tooltip (`feedback.strong.*`, `8px`, borderless, `max-w:200px`).
#[derive(Clone)]
pub struct GlTooltip {
    text: SharedString,
    placement: GlTooltipPlacement,
    key_binding: Option<Kbd>,
}

impl GlTooltip {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self { text: text.into(), placement: GlTooltipPlacement::Top, key_binding: None }
    }

    pub fn placement(mut self, p: GlTooltipPlacement) -> Self { self.placement = p; self }
    pub fn key_binding(mut self, kbd: Kbd) -> Self { self.key_binding = Some(kbd); self }
    pub fn get_placement(&self) -> GlTooltipPlacement { self.placement }

    /// Build a Pajamas-styled tooltip view suitable for GPUI `.tooltip(|w, cx| ...)`.
    pub fn build(self, window: &mut Window, cx: &mut App) -> AnyView {
        let dark = cx.pajamas_is_dark();
        let (bg, fg) = strong_tooltip_colors(dark);
        let mut tip = Tooltip::new(self.text)
            .bg(bg).text_color(fg).border_0().rounded(BorderRadius::Lg.px())
            .py(px(SpacingScale::S3)).px(px(SpacingScale::S4)).max_w(px(200.0))
            .shadow(ShadowLevel::Md.box_shadows(dark));
        if let Some(kbd) = self.key_binding {
            tip = tip.key_binding(Some(kbd));
        }
        tip.build(window, cx)
    }

    /// Attach this tooltip to any stateful interactive element.
    pub fn attach<E: StatefulInteractiveElement>(self, el: E) -> E {
        el.tooltip(move |window, cx| self.clone().build(window, cx))
    }

    /// Wrap a trigger with a `TooltipPositioner` popup honoring [`GlTooltipPlacement`] with viewport flip/clamp.
    pub fn wrap(
        self,
        id: impl Into<ElementId>,
        trigger: impl IntoElement,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let root_id: ElementId = id.into();
        let dark = cx.pajamas_is_dark();
        let (bg, fg) = strong_tooltip_colors(dark);
        let hovered = window.use_keyed_state(child_id(&root_id, "hov"), cx, |_, _| false);
        let bounds = window.use_keyed_state(child_id(&root_id, "bnd"), cx, |_, _| Bounds::<Pixels>::default());
        let fh = keyed_focus_handle(&root_id, "fh", None, window, cx);
        let visible = *hovered.read(cx) || fh.is_focused(window);
        let trigger_bounds = *bounds.read(cx);
        let (hov_cb, bnd_cb) = (hovered.clone(), bounds.clone());

        let host = div()
            .id(root_id.clone())
            .track_focus(&fh)
            .on_hover(move |h, _, cx| { hov_cb.update(cx, |v, cx| { *v = *h; cx.notify(); }); })
            .on_prepaint(move |b, _, cx| { bnd_cb.update(cx, |v, _| *v = b); })
            .child(trigger);

        let mut container = div().relative().child(host);
        if visible {
            let popup = div()
                .id(child_id(&root_id, "popup"))
                .role(Role::Tooltip)
                .bg(bg).text_color(fg).text_size(TypeScale::S100.px())
                .rounded(BorderRadius::Lg.px())
                .py(px(SpacingScale::S3)).px(px(SpacingScale::S4))
                .max_w(px(200.0)).shadow(ShadowLevel::Md.box_shadows(dark))
                .flex().items_center().gap(px(SpacingScale::S2))
                .child(self.text)
                .children(self.key_binding);
            let positioned = TooltipPositioner::new(trigger_bounds)
                .placement(self.placement.to_gpui_placement())
                .offset(px(6.0))
                .child(popup);
            container = container.child(deferred(positioned).with_priority(200));
        }
        container.into_any_element()
    }
}
