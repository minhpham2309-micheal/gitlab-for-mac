//! Pajamas `GlToken` (squared touching corners for search pairs, optional `GlAvatar` prefix).

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gitlab::GitLab;
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{
    require_token_color, token_keys, ActivePajamasTokens as _,
};

use super::avatar::{GlAvatar, GlAvatarShape, GlAvatarSize};
use super::child_id;

/// Official Pajamas token variants (`Default`, `SearchType`, `SearchValue`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlTokenVariant {
    #[default]
    Default,
    SearchType,
    SearchValue,
}

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Single removable Pajamas token pill (`GlToken`) with optional avatar prefix & squared join corners.
#[derive(Clone)]
pub struct GlToken {
    id: ElementId,
    label: SharedString,
    variant: GlTokenVariant,
    icon: Option<SharedString>,
    avatar: Option<GlAvatar>,
    view_only: bool,
    on_close: Option<ClickCb>,
}

impl GlToken {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            variant: GlTokenVariant::Default,
            icon: None,
            avatar: None,
            view_only: false,
            on_close: None,
        }
    }

    pub fn variant(mut self, v: GlTokenVariant) -> Self { self.variant = v; self }
    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self { self.icon = Some(icon.into()); self }
    pub fn avatar(mut self, avatar: GlAvatar) -> Self { self.avatar = Some(avatar); self }
    pub fn view_only(mut self, view_only: bool) -> Self { self.view_only = view_only; self }
    pub fn on_close(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    /// Render with full `GlAvatar` image loading when a mutable `App` + optional `GitLab` client are available.
    pub fn render_with_client(self, client: Option<&GitLab>, cx: &mut App) -> AnyElement {
        let avatar_el = self.avatar.as_ref().map(|av| av.clone().size(GlAvatarSize::Px16).render(client, cx));
        self.render_inner(avatar_el, cx)
    }

    pub fn render(self, cx: &App) -> AnyElement {
        self.render_inner(None, cx)
    }

    fn render_inner(self, pre_rendered_avatar: Option<AnyElement>, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let fg = require_token_color(token_keys::TOKEN_FOREGROUND_COLOR, dark);
        let bg_key = match self.variant {
            GlTokenVariant::Default => token_keys::TOKEN_BACKGROUND_COLOR,
            GlTokenVariant::SearchType => token_keys::FILTERED_SEARCH_TOKEN_TYPE_BACKGROUND_COLOR_DEFAULT,
            GlTokenVariant::SearchValue => token_keys::FILTERED_SEARCH_TOKEN_DATA_BACKGROUND_COLOR_DEFAULT,
        };
        let bg = require_token_color(bg_key, dark);

        let mut el = div()
            .id(self.id.clone())
            .h(px(22.0))
            .pl(px(SpacingScale::S3))
            .pr(px(if self.view_only || self.on_close.is_none() { SpacingScale::S3 } else { SpacingScale::S2 }))
            .bg(bg)
            .text_color(fg)
            .text_size(TypeScale::S100.px())
            .flex()
            .items_center()
            .gap(px(SpacingScale::S2));

        el = match self.variant {
            GlTokenVariant::Default => el.rounded(BorderRadius::Md.px()),
            GlTokenVariant::SearchType => el.rounded_l(BorderRadius::Md.px()).rounded_r_none(),
            GlTokenVariant::SearchValue => el.rounded_r(BorderRadius::Md.px()).rounded_l_none(),
        };

        if let Some(av_el) = pre_rendered_avatar {
            el = el.child(av_el);
        } else if let Some(av) = self.avatar {
            let (av_bg, av_fg) = crate::gpui_app::avatar::entity_tint(av.name(), dark);
            let av_bd = require_token_color(token_keys::AVATAR_BORDER_COLOR_DEFAULT, dark);
            let radius = match av.get_shape() {
                GlAvatarShape::Circle => BorderRadius::Full.px(),
                GlAvatarShape::Rect => BorderRadius::Md.px(),
            };
            el = el.child(
                div()
                    .size(px(GlAvatarSize::Px16.raw_px()))
                    .rounded(radius)
                    .border_1()
                    .border_color(av_bd)
                    .bg(av_bg)
                    .text_color(av_fg)
                    .text_size(px(9.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::gpui_app::avatar::initial_char(av.name())),
            );
        } else if let Some(icon) = self.icon {
            el = el.child(GlIcon::new(icon).size(GlIconSize::Px12).color(fg).build(cx));
        }

        el = el.child(self.label);
        if !self.view_only
            && let Some(cb) = self.on_close
        {
            el = el.child(
                div()
                    .id(child_id(&self.id, "close"))
                    .aria_label("Remove token")
                    .cursor_pointer()
                    .child(GlIcon::new("close-xs").size(GlIconSize::Px12).color(fg).build(cx))
                    .on_click(move |ev, w, cx| {
                        cx.stop_propagation();
                        cb(ev, w, cx);
                    }),
            );
        }
        el.into_any_element()
    }
}
