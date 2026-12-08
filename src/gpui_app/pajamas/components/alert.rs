//! Pajamas `GlAlert` (5 semantic variants, 3 layouts, dismissible with `Presence`, actions).

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, Hsla, InteractiveElement as _,
    IntoElement as _, ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::motion::{presets::fade_presence, MotionContext};
use crate::gpui_app::pajamas::tokens::{
    require_token_color, ActivePajamasTokens as _, PajamasTokens,
};

use super::button::{GlButton, GlButtonCategory, GlButtonSize, GlButtonVariant};
use super::button_extras::GlCloseButton;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlAlertVariant { #[default] Info, Warning, Danger, Success, Tip }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlAlertLayout { #[default] InPage, PageLevel, Global }

impl GlAlertVariant {
    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::Info => "information-o",
            Self::Warning => "warning",
            Self::Danger => "error",
            Self::Success => "check-circle",
            Self::Tip => "bulb",
        }
    }

    const fn token_slug(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Danger => "danger",
            Self::Success => "success",
            Self::Tip => "neutral",
        }
    }

    pub fn colors(self, dark: bool) -> (Hsla, Hsla, Hsla) {
        let slug = self.token_slug();
        let bg = require_token_color(&format!("alert.{slug}.background.color"), dark);
        let border = require_token_color(&format!("alert.{slug}.border.color"), dark);
        let icon = require_token_color(&format!("feedback.{slug}.icon.color"), dark);
        (bg, border, icon)
    }

    pub fn title_color(self, dark: bool) -> Hsla {
        require_token_color(&format!("alert.{}.title.color", self.token_slug()), dark)
    }
}

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Pajamas alert banner with optional title, primary/secondary actions, and dismiss fade.
#[derive(Clone)]
pub struct GlAlert {
    id: ElementId,
    title: Option<SharedString>,
    body: SharedString,
    variant: GlAlertVariant,
    layout: GlAlertLayout,
    visible: bool,
    dismissible: bool,
    sticky: bool,
    primary_action: Option<(SharedString, ClickCb)>,
    secondary_action: Option<(SharedString, ClickCb)>,
    on_dismiss: Option<ClickCb>,
    motion_ctx: MotionContext,
}

impl GlAlert {
    pub fn new(id: impl Into<ElementId>, body: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: None,
            body: body.into(),
            variant: GlAlertVariant::Info,
            layout: GlAlertLayout::InPage,
            visible: true,
            dismissible: true,
            sticky: false,
            primary_action: None,
            secondary_action: None,
            on_dismiss: None,
            motion_ctx: MotionContext::system(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self { self.title = Some(title.into()); self }
    pub fn variant(mut self, variant: GlAlertVariant) -> Self { self.variant = variant; self }
    pub fn layout(mut self, layout: GlAlertLayout) -> Self { self.layout = layout; self }
    pub fn visible(mut self, visible: bool) -> Self { self.visible = visible; self }
    pub fn dismissible(mut self, dismissible: bool) -> Self { self.dismissible = dismissible; self }
    pub fn sticky(mut self, sticky: bool) -> Self { self.sticky = sticky; self }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self {
        self.motion_ctx = MotionContext::with_override(r);
        self
    }

    pub fn primary_action(
        mut self,
        label: impl Into<SharedString>,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.primary_action = Some((label.into(), Rc::new(f)));
        self
    }

    pub fn secondary_action(
        mut self,
        label: impl Into<SharedString>,
        f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.secondary_action = Some((label.into(), Rc::new(f)));
        self
    }

    pub fn on_dismiss(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let presence = fade_presence(self.id.clone(), self.visible, self.motion_ctx, window, cx);
        if !presence.should_render() {
            return div().into_any_element();
        }
        let dark = cx.pajamas_is_dark();
        let t = PajamasTokens::for_mode(dark);
        let (bg, border, icon_color) = self.variant.colors(dark);

        let mut content = div().flex_1().min_w_0().flex().flex_col().gap(px(SpacingScale::S2));
        if let Some(title) = self.title {
            let title_fg = self.variant.title_color(dark);
            content = content.child(
                div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Bold.weight())
                    .text_color(title_fg).child(title),
            );
        }
        content = content.child(div().text_size(TypeScale::S300.px()).text_color(t.text_default.hsla()).child(self.body));

        if self.primary_action.is_some() || self.secondary_action.is_some() {
            let mut actions = div().pt(px(SpacingScale::S2)).flex().items_center().gap(px(SpacingScale::S3));
            if let Some((label, cb)) = self.primary_action {
                let pid = ElementId::NamedChild(self.id.clone().into(), "pri".into());
                let v = if self.variant == GlAlertVariant::Danger { GlButtonVariant::Danger } else { GlButtonVariant::Confirm };
                actions = actions.child(GlButton::new(pid).label(label).variant(v).size(GlButtonSize::Small)
                    .on_click(move |ev, w, cx| cb(ev, w, cx)).render(cx));
            }
            if let Some((label, cb)) = self.secondary_action {
                let sid = ElementId::NamedChild(self.id.clone().into(), "sec".into());
                actions = actions.child(GlButton::new(sid).label(label).category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
                    .on_click(move |ev, w, cx| cb(ev, w, cx)).render(cx));
            }
            content = content.child(actions);
        }

        let close_el = self.dismissible.then(|| {
            let cid = ElementId::NamedChild(self.id.clone().into(), "close".into());
            let mut btn = GlCloseButton::new(cid);
            if let Some(cb) = self.on_dismiss {
                btn = btn.on_click(move |ev, w, cx| cb(ev, w, cx));
            }
            btn.render(cx)
        });

        let radius = match self.layout { GlAlertLayout::InPage => BorderRadius::Lg.px(), _ => BorderRadius::None.px() };
        div()
            .id(self.id)
            .w_full()
            .p(px(SpacingScale::S4))
            .rounded(radius)
            .border_1()
            .border_color(border)
            .bg(bg)
            .opacity(presence.progress.clamp(0.0, 1.0))
            .flex()
            .items_start()
            .gap(px(SpacingScale::S3))
            .child(div().pt(px(2.0)).child(GlIcon::new(self.variant.icon_name()).size(GlIconSize::Px16).color(icon_color).build(cx)))
            .child(content)
            .children(close_el)
            .into_any_element()
    }
}
