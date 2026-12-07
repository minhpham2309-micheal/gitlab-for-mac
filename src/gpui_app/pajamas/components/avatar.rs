//! Pajamas `GlAvatar`, `GlAvatarLabeled`, `GlAvatarLink`, and `GlAvatarsInline`.
//!
//! Supports offline deterministic identicons (for Catalog & headless tests) and
//! optional authenticated `ImageCache` avatars (for live app screens).

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gitlab::GitLab;
use crate::gpui_app::avatar::{render_avatar, render_entity_avatar};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlAvatarSize { Px16, Px24, #[default] Px32, Px40, Px48, Px64, Px96 }

impl GlAvatarSize {
    pub const fn raw_px(self) -> f32 {
        match self {
            Self::Px16 => 16.0, Self::Px24 => 24.0, Self::Px32 => 32.0, Self::Px40 => 40.0,
            Self::Px48 => 48.0, Self::Px64 => 64.0, Self::Px96 => 96.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlAvatarShape { #[default] Circle, Rect }

/// Pajamas avatar primitive with offline identicon fallback.
#[derive(Debug, Clone)]
pub struct GlAvatar {
    name: SharedString,
    avatar_url: Option<SharedString>,
    size: GlAvatarSize,
    shape: GlAvatarShape,
}

impl GlAvatar {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            avatar_url: None,
            size: GlAvatarSize::Px32,
            shape: GlAvatarShape::Circle,
        }
    }

    pub fn url(mut self, url: impl Into<SharedString>) -> Self { self.avatar_url = Some(url.into()); self }
    pub fn size(mut self, size: GlAvatarSize) -> Self { self.size = size; self }
    pub fn shape(mut self, shape: GlAvatarShape) -> Self { self.shape = shape; self }

    pub fn render(self, client: Option<&GitLab>, cx: &mut App) -> AnyElement {
        let size_px = px(self.size.raw_px());
        let url = self.avatar_url.as_deref();
        match self.shape {
            GlAvatarShape::Circle => render_avatar(url, self.name.as_ref(), size_px, client, cx).into_any_element(),
            GlAvatarShape::Rect => render_entity_avatar(url, self.name.as_ref(), size_px, client, cx).into_any_element(),
        }
    }
}

/// Pajamas avatar paired with primary label and optional secondary sub-label.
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
        let mut text_col = div()
            .flex()
            .flex_col()
            .min_w_0()
            .child(
                div()
                    .text_size(TypeScale::S300.px())
                    .font_weight(FontWeightToken::Medium.weight())
                    .text_color(t.text_default.hsla())
                    .child(self.label),
            );
        if let Some(sub) = self.sub_label {
            text_col = text_col.child(
                div()
                    .text_size(TypeScale::S100.px())
                    .text_color(t.text_subtle.hsla())
                    .child(sub),
            );
        }
        div().flex().items_center().gap(px(SpacingScale::S3)).child(av).child(text_col).into_any_element()
    }
}

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Clickable avatar wrapper (`GlAvatarLink`).
#[derive(Clone)]
pub struct GlAvatarLink {
    id: ElementId,
    avatar: GlAvatar,
    on_click: Option<ClickCb>,
}

impl GlAvatarLink {
    pub fn new(id: impl Into<ElementId>, avatar: GlAvatar) -> Self {
        Self { id: id.into(), avatar, on_click: None }
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    pub fn render(self, client: Option<&GitLab>, cx: &mut App) -> AnyElement {
        let av = self.avatar.render(client, cx);
        let mut el = div().id(self.id).cursor_pointer().child(av);
        if let Some(cb) = self.on_click {
            el = el.on_click(move |ev, w, cx| cb(ev, w, cx));
        }
        el.into_any_element()
    }
}

/// Overlapped inline avatar stack with `+N` overflow badge (`GlAvatarsInline`).
#[derive(Debug, Clone)]
pub struct GlAvatarsInline {
    avatars: Vec<GlAvatar>,
    max_visible: usize,
    size: GlAvatarSize,
}

impl GlAvatarsInline {
    pub fn new(avatars: Vec<GlAvatar>) -> Self {
        Self { avatars, max_visible: 5, size: GlAvatarSize::Px24 }
    }

    pub fn max_visible(mut self, max: usize) -> Self { self.max_visible = max.max(1); self }
    pub fn size(mut self, size: GlAvatarSize) -> Self { self.size = size; self }

    pub fn overflow_count(&self) -> usize {
        self.avatars.len().saturating_sub(self.max_visible)
    }

    pub fn render(self, client: Option<&GitLab>, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let overflow = self.overflow_count();
        let overlap = px(-(self.size.raw_px() * 0.25).round());
        let mut row = div().flex().items_center();
        for (idx, avatar) in self.avatars.into_iter().take(self.max_visible).enumerate() {
            let rendered = avatar.size(self.size).render(client, cx);
            let mut slot = div()
                .rounded(BorderRadius::Full.px())
                .border_1()
                .border_color(t.bg_default.hsla())
                .child(rendered);
            if idx > 0 {
                slot = slot.ml(overlap);
            }
            row = row.child(slot);
        }
        if overflow > 0 {
            let sz = px(self.size.raw_px());
            row = row.child(
                div()
                    .ml(overlap)
                    .size(sz)
                    .rounded(BorderRadius::Full.px())
                    .border_1()
                    .border_color(t.bg_default.hsla())
                    .bg(t.status_neutral_bg.hsla())
                    .text_color(t.status_neutral_text.hsla())
                    .text_size(TypeScale::S100.px())
                    .font_weight(FontWeightToken::Semibold.weight())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(format!("+{overflow}")),
            );
        }
        row.into_any_element()
    }
}
