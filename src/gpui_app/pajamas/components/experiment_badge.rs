//! Pajamas `GlExperimentBadge` (`neutral`, no icon, default `Experiment`, built-in `GlPopover`).

use std::rc::Rc;

use gpui_kit::{
    div, AnyElement, App, ClickEvent, ElementId, FocusHandle, ParentElement as _,
    SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::TypeScale;
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::badge::{GlBadge, GlBadgeVariant};
use super::{child_id, popover::GlPopover};

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Lifecycle stage displayed by [`GlExperimentBadge`] (defaults to `Experiment` per Pajamas).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlExperimentStage {
    #[default]
    Experiment,
    Beta,
}

impl GlExperimentStage {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Experiment => "Experiment",
            Self::Beta => "Beta",
        }
    }

    pub const fn popover_title(self) -> &'static str {
        match self {
            Self::Experiment => "What is an Experiment?",
            Self::Beta => "What is a Beta?",
        }
    }

    pub const fn default_description(self) -> &'static str {
        match self {
            Self::Experiment => "An experimental feature under active development and subject to change or removal.",
            Self::Beta => "A beta feature ready for broad feedback before general availability.",
        }
    }
}

/// Pajamas Experiment / Beta neutral badge with built-in explanatory [`GlPopover`].
#[derive(Clone)]
pub struct GlExperimentBadge {
    id: ElementId,
    stage: GlExperimentStage,
    description: Option<SharedString>,
    focus_handle: Option<FocusHandle>,
    on_click: Option<ClickCb>,
}

impl GlExperimentBadge {
    pub fn new(id: impl Into<ElementId>, stage: GlExperimentStage) -> Self {
        Self { id: id.into(), stage, description: None, focus_handle: None, on_click: None }
    }

    pub fn experiment(id: impl Into<ElementId>) -> Self {
        Self::new(id, GlExperimentStage::Experiment)
    }

    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }

    pub fn focus_handle(mut self, fh: FocusHandle) -> Self {
        self.focus_handle = Some(fh);
        self
    }

    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let mut badge = GlBadge::new(child_id(&self.id, "badge"))
            .label(self.stage.label())
            .variant(GlBadgeVariant::Neutral);
        if let Some(cb) = self.on_click {
            if let Some(fh) = self.focus_handle {
                badge = badge.focus_handle(fh);
            }
            badge = badge.on_click(move |ev, w, cx| cb(ev, w, cx));
            return badge.render(cx);
        }

        let body_text = self
            .description
            .unwrap_or_else(|| SharedString::from(self.stage.default_description()));
        let mut popover = GlPopover::new(self.id)
            .title(self.stage.popover_title())
            .show_close_button(true)
            .trigger(badge.render(cx))
            .content(move |_, _, cx| {
                let t = cx.pajamas();
                div()
                    .text_size(TypeScale::S100.px())
                    .text_color(t.text_default.hsla())
                    .child(body_text.clone())
            });
        // Attach focus handle only once (on the popover trigger) to avoid duplicate FocusHandle collisions.
        if let Some(fh) = self.focus_handle {
            popover = popover.trigger_focus_handle(fh);
        }
        popover.render(cx)
    }
}
