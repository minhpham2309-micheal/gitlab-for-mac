//! Pajamas `GlAvatar`, `GlAvatarLabeled`, `GlAvatarLink`, and `GlAvatarsInline` (`[16,24,32,48,64,96]`).

use std::rc::Rc;

use gpui_kit::{
    div, px, transparent_black, AnyElement, App, ClickEvent, ElementId, FocusHandle,
    InteractiveElement as _, IntoElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gitlab::GitLab;
use crate::gpui_app::avatar::{rect_avatar_radius, render_avatar, render_entity_avatar};
use crate::gpui_app::pajamas::foundations::{BorderRadius, FocusRing, FontWeightToken, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys as k, ActivePajamasTokens as _};

use super::{child_id, keyed_focus_handle, tooltip::GlTooltip};

/// Strict Pajamas avatar diameter scale (`16`, `24`, `32`, `48`, `64`, `96px`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlAvatarSize { Px16, Px24, #[default] Px32, Px48, Px64, Px96 }

impl GlAvatarSize {
    pub const fn raw_px(self) -> f32 {
        match self {
            Self::Px16 => 16.0, Self::Px24 => 24.0, Self::Px32 => 32.0,
            Self::Px48 => 48.0, Self::Px64 => 64.0, Self::Px96 => 96.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlAvatarShape { #[default] Circle, Rect }

/// Pajamas avatar primitive with offline token-driven identicon fallback.
#[derive(Debug, Clone)]
pub struct GlAvatar {
    name: SharedString,
    avatar_url: Option<SharedString>,
    size: GlAvatarSize,
    shape: GlAvatarShape,
}

impl GlAvatar {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self { name: name.into(), avatar_url: None, size: GlAvatarSize::Px32, shape: GlAvatarShape::Circle }
    }
    pub fn url(mut self, url: impl Into<SharedString>) -> Self { self.avatar_url = Some(url.into()); self }
    pub fn size(mut self, size: GlAvatarSize) -> Self { self.size = size; self }
    pub fn shape(mut self, shape: GlAvatarShape) -> Self { self.shape = shape; self }
    pub fn name(&self) -> &str { self.name.as_ref() }
    pub fn get_shape(&self) -> GlAvatarShape { self.shape }

    pub fn render(self, client: Option<&GitLab>, cx: &mut App) -> AnyElement {
        let size_px = px(self.size.raw_px());
        let url = self.avatar_url.as_deref();
        match self.shape {
            GlAvatarShape::Circle => render_avatar(url, self.name.as_ref(), size_px, client, cx).into_any_element(),
            GlAvatarShape::Rect => render_entity_avatar(url, self.name.as_ref(), size_px, client, cx).into_any_element(),
        }
    }
}

/// Pajamas avatar paired with `600`/`text_strong` label and `14px` subtle sub-label.
#[derive(Debug, Clone)]
pub struct GlAvatarLabeled {
    avatar: GlAvatar,
    label: SharedString,
    sub_label: Option<SharedString>,
}

impl GlAvatarLabeled {
    pub fn new(avatar: GlAvatar, label: impl Into<SharedString>) -> Self {
        Self { avatar, label: label.into(), sub_label: None }
    }
    pub fn sub_label(mut self, sub: impl Into<SharedString>) -> Self { self.sub_label = Some(sub.into()); self }

    pub fn render(self, client: Option<&GitLab>, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let av = self.avatar.render(client, cx);
        let text_col = div()
            .flex().flex_col().min_w_0()
            .child(
                div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Bold.weight())
                    .text_color(t.text_strong.hsla()).child(self.label),
            )
            .children(self.sub_label.map(|sub| {
                div().text_size(TypeScale::S300.px()).text_color(t.text_subtle.hsla()).child(sub)
            }));
        div().flex().items_center().gap(px(SpacingScale::S3)).child(av).child(text_col).into_any_element()
    }
}

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Clickable avatar wrapper (`GlAvatarLink`) with hover border and keyboard [`FocusRing`].
#[derive(Clone)]
pub struct GlAvatarLink {
    id: ElementId,
    avatar: GlAvatar,
    focus_handle: Option<FocusHandle>,
    on_click: Option<ClickCb>,
}

impl GlAvatarLink {
    pub fn new(id: impl Into<ElementId>, avatar: GlAvatar) -> Self {
        Self { id: id.into(), avatar, focus_handle: None, on_click: None }
    }
    pub fn focus_handle(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f)); self
    }

    pub fn render_focusable(mut self, client: Option<&GitLab>, window: &mut Window, cx: &mut App) -> AnyElement {
        let fh = keyed_focus_handle(&self.id, "fh", self.focus_handle.take(), window, cx);
        self.focus_handle(fh).render(client, cx)
    }

    pub fn render(self, client: Option<&GitLab>, cx: &mut App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let hover_border = require_token_color(k::AVATAR_BORDER_COLOR_HOVER, dark);
        let radius = match self.avatar.shape {
            GlAvatarShape::Circle => BorderRadius::Full.px(),
            GlAvatarShape::Rect => rect_avatar_radius(px(self.avatar.size.raw_px())),
        };
        let av = self.avatar.render(client, cx);
        let mut el = div()
            .id(self.id).rounded(radius).border_1().border_color(transparent_black())
            .cursor_pointer().hover(move |s| s.border_color(hover_border)).child(av);
        if let Some(fh) = &self.focus_handle {
            el = el.track_focus(fh).focus(move |s| s.shadow(FocusRing::shadows(dark)));
        }
        if let Some(cb) = self.on_click { el = el.on_click(move |ev, w, cx| cb(ev, w, cx)); }
        el.into_any_element()
    }
}

/// Overlapped inline avatar stack with expandable `+N` pill and overflow tooltip (`GlAvatarsInline`).
#[derive(Debug, Clone)]
pub struct GlAvatarsInline {
    id: ElementId,
    avatars: Vec<GlAvatar>,
    max_visible: usize,
    size: GlAvatarSize,
    expanded: bool,
}

impl GlAvatarsInline {
    pub fn new(avatars: Vec<GlAvatar>) -> Self {
        Self { id: "gl-avatars-inline".into(), avatars, max_visible: 5, size: GlAvatarSize::Px24, expanded: false }
    }
    pub fn id(mut self, id: impl Into<ElementId>) -> Self { self.id = id.into(); self }
    pub fn max_visible(mut self, max: usize) -> Self { self.max_visible = max.max(1); self }
    pub fn size(mut self, size: GlAvatarSize) -> Self { self.size = size; self }
    pub fn expanded(mut self, expanded: bool) -> Self { self.expanded = expanded; self }
    pub fn overflow_count(&self) -> usize { self.avatars.len().saturating_sub(self.max_visible) }

    pub fn render_expandable(self, client: Option<&GitLab>, window: &mut Window, cx: &mut App) -> AnyElement {
        let st = window.use_keyed_state(child_id(&self.id, "expanded"), cx, |_, _| self.expanded);
        let is_exp = *st.read(cx);
        self.render_inner(client, is_exp, Some(st), cx)
    }
    pub fn render(self, client: Option<&GitLab>, cx: &mut App) -> AnyElement {
        let exp = self.expanded;
        self.render_inner(client, exp, None, cx)
    }
    fn render_inner(
        self, client: Option<&GitLab>, expanded: bool,
        toggle_st: Option<gpui_kit::Entity<bool>>, cx: &mut App,
    ) -> AnyElement {
        let t = cx.pajamas();
        let ring = t.bg_default.hsla();
        let (overflow, visible_cap) = if expanded { (0, self.avatars.len()) } else { (self.overflow_count(), self.max_visible) };
        let hidden_tip: Option<SharedString> = (overflow > 0).then(|| {
            self.avatars.iter().skip(self.max_visible).map(GlAvatar::name).collect::<Vec<_>>().join(", ").into()
        });
        let overlap = px(-(self.size.raw_px() * 0.25).round());

        let mut row = div().id(self.id.clone()).flex().items_center();
        for (idx, avatar) in self.avatars.into_iter().take(visible_cap).enumerate() {
            let slot_radius = match avatar.shape {
                GlAvatarShape::Circle => BorderRadius::Full.px(),
                GlAvatarShape::Rect => rect_avatar_radius(px(self.size.raw_px())),
            };
            let mut slot = div().rounded(slot_radius).border_1().border_color(ring)
                .child(avatar.size(self.size).render(client, cx));
            if idx > 0 { slot = slot.ml(overlap); }
            row = row.child(slot);
        }
        if let Some(tip) = hidden_tip {
            let mut pill = div()
                .id(child_id(&self.id, "more")).ml(overlap).size(px(self.size.raw_px()))
                .rounded(BorderRadius::Full.px()).border_1().border_color(ring)
                .bg(t.status_neutral_bg.hsla()).text_color(t.status_neutral_text.hsla())
                .text_size(TypeScale::S100.px()).font_weight(FontWeightToken::Bold.weight())
                .flex().items_center().justify_center()
                .tooltip(move |w, cx| GlTooltip::new(tip.clone()).build(w, cx))
                .child(format!("+{overflow}"));
            if let Some(st) = toggle_st {
                pill = pill.cursor_pointer().on_click(move |_, _, cx| st.update(cx, |v, cx| { *v = true; cx.notify(); }));
            }
            row = row.child(pill);
        }
        row.into_any_element()
    }
}
