//! Pajamas `GlBadge` (6 semantic variants from compiled contextual tokens) and `GlExperimentBadge`.

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, Hsla, InteractiveElement as _,
    IntoElement as _, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{token_color, ActivePajamasTokens as _, PajamasTokens};

/// Official Pajamas badge semantic variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlBadgeVariant {
    #[default]
    Neutral,
    Info,
    Success,
    Warning,
    Danger,
    Tier,
}

#[derive(Debug, Clone, Copy)]
pub struct BadgeColors {
    pub bg: Hsla,
    pub bg_hover: Hsla,
    pub fg: Hsla,
    pub icon: Hsla,
}

impl GlBadgeVariant {
    pub fn colors(self, dark: bool) -> BadgeColors {
        let t = PajamasTokens::for_mode(dark);
        let slug = match self {
            Self::Neutral => "neutral",
            Self::Info => "info",
            Self::Success => "success",
            Self::Warning => "warning",
            Self::Danger => "danger",
            Self::Tier => "tier",
        };
        let tk = |key: &str, fb: Hsla| token_color(key, dark).unwrap_or(fb);
        let (fb_bg, fb_icon, fb_fg) = match self {
            Self::Neutral => (t.status_neutral_bg.hsla(), t.status_neutral_icon.hsla(), t.status_neutral_text.hsla()),
            Self::Info => (t.status_info_bg.hsla(), t.status_info_icon.hsla(), t.status_info_text.hsla()),
            Self::Success => (t.status_success_bg.hsla(), t.status_success_icon.hsla(), t.status_success_text.hsla()),
            Self::Warning => (t.status_warning_bg.hsla(), t.status_warning_icon.hsla(), t.status_warning_text.hsla()),
            Self::Danger => (t.status_danger_bg.hsla(), t.status_danger_icon.hsla(), t.status_danger_text.hsla()),
            Self::Tier => (t.status_brand_bg.hsla(), t.status_brand_icon.hsla(), t.status_brand_text.hsla()),
        };
        BadgeColors {
            bg: tk(&format!("badge.{slug}.background.color.default"), fb_bg),
            bg_hover: tk(&format!("badge.{slug}.background.color.hover"), fb_bg),
            fg: tk(&format!("badge.{slug}.text.color.default"), fb_fg),
            icon: tk(&format!("badge.{slug}.icon.color.default"), fb_icon),
        }
    }
}

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Pajamas status/count pill badge supporting icon-only and interactive modes.
#[derive(Clone)]
pub struct GlBadge {
    id: ElementId,
    label: Option<SharedString>,
    icon: Option<SharedString>,
    variant: GlBadgeVariant,
    on_click: Option<ClickCb>,
}

impl GlBadge {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            icon: None,
            variant: GlBadgeVariant::Neutral,
            on_click: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self { self.label = Some(label.into()); self }
    pub fn icon(mut self, name: impl Into<SharedString>) -> Self { self.icon = Some(name.into()); self }
    pub fn variant(mut self, variant: GlBadgeVariant) -> Self { self.variant = variant; self }
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let colors = self.variant.colors(cx.pajamas_is_dark());
        let icon_only = self.label.is_none() && self.icon.is_some();
        let mut el = div()
            .id(self.id)
            .h(px(20.0))
            .px(px(if icon_only { 4.0 } else { SpacingScale::S3 }))
            .rounded(BorderRadius::Full.px())
            .bg(colors.bg)
            .text_color(colors.fg)
            .text_size(TypeScale::S100.px())
            .font_weight(FontWeightToken::Medium.weight())
            .flex()
            .items_center()
            .justify_center()
            .gap(px(SpacingScale::S2));

        if let Some(icon_name) = self.icon {
            el = el.child(GlIcon::new(icon_name).size(GlIconSize::Px12).color(colors.icon).build(cx));
        }
        if let Some(label) = self.label {
            el = el.child(label);
        }
        if let Some(cb) = self.on_click {
            el = el
                .cursor_pointer()
                .hover(move |s| s.bg(colors.bg_hover))
                .on_click(move |ev, w, cx| cb(ev, w, cx));
        }
        el.into_any_element()
    }
}

/// Lifecycle stage displayed by [`GlExperimentBadge`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlExperimentStage {
    #[default]
    Beta,
    Experiment,
}

/// Pajamas Beta / Experiment badge pill with optional info click hook.
#[derive(Clone)]
pub struct GlExperimentBadge {
    id: ElementId,
    stage: GlExperimentStage,
    on_click: Option<ClickCb>,
}

impl GlExperimentBadge {
    pub fn new(id: impl Into<ElementId>, stage: GlExperimentStage) -> Self {
        Self { id: id.into(), stage, on_click: None }
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let text = match self.stage {
            GlExperimentStage::Beta => "Beta",
            GlExperimentStage::Experiment => "Experiment",
        };
        let mut badge = GlBadge::new(self.id)
            .label(text)
            .icon("tanuki-ai")
            .variant(GlBadgeVariant::Tier);
        if let Some(cb) = self.on_click {
            badge = badge.on_click(move |ev, w, cx| cb(ev, w, cx));
        }
        badge.render(cx)
    }
}
