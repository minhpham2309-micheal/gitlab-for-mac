//! Pajamas Merge Request Object (`GlMergeRequestHeader`, `GlMergeRequestCard`).

use gpui_kit::{
    div, px, AnyElement, App, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::charts::{GlMiniPipelineGraph, GlPipelineStage};
use crate::gpui_app::pajamas::components::{
    GlAlert, GlAlertVariant, GlAvatar, GlAvatarSize, GlAvatarsInline, GlBadge, GlBadgeVariant,
    GlClipboardButton,
};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

/// Canonical GitLab Merge Request lifecycle state (`Open`, `Merged`, `Closed`, `Locked`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlMrState { #[default] Open, Merged, Closed, Locked }

impl GlMrState {
    pub const fn label(self) -> &'static str {
        match self { Self::Open => "Open", Self::Merged => "Merged", Self::Closed => "Closed", Self::Locked => "Locked" }
    }
    pub const fn icon_name(self) -> &'static str {
        match self {
            Self::Open => "merge-request", Self::Merged => "merge",
            Self::Closed => "merge-request-close", Self::Locked => "lock",
        }
    }
    pub const fn badge_variant(self) -> GlBadgeVariant {
        match self {
            Self::Open => GlBadgeVariant::Success, Self::Merged => GlBadgeVariant::Info,
            Self::Closed => GlBadgeVariant::Danger, Self::Locked => GlBadgeVariant::Neutral,
        }
    }
}

/// Offline/UI data spec for [`GlMergeRequestHeader`] and [`GlMergeRequestCard`].
#[derive(Debug, Clone)]
pub struct GlMrSpec {
    pub iid: u64,
    pub title: SharedString,
    pub draft: bool,
    pub state: GlMrState,
    pub source_branch: SharedString,
    pub target_branch: SharedString,
    pub approvals: u32,
    pub approvals_required: u32,
    pub reviewers: Vec<SharedString>,
    pub pipeline_stages: Vec<GlPipelineStage>,
    pub has_conflicts: bool,
    pub pipeline_creating: bool,
    pub updated_label: SharedString,
}

fn render_branch_badge(id: ElementId, branch: SharedString, cx: &App) -> AnyElement {
    let t = cx.pajamas();
    div().flex().items_center().gap(px(2.0)).px(px(SpacingScale::S2)).py(px(2.0))
        .rounded(BorderRadius::Sm.px()).bg(t.bg_subtle.hsla()).border_1().border_color(t.border_subtle.hsla())
        .child(div().font_family("GitLab Mono").text_size(TypeScale::S100.px()).text_color(t.text_default.hsla()).child(branch.clone()))
        .child(GlClipboardButton::new(id, branch).render(cx))
        .into_any_element()
}

/// Pajamas Merge Request header metadata bar (state, Draft pill, `!iid`, branches, approvals, reviewers).
pub struct GlMergeRequestHeader { id: ElementId, spec: GlMrSpec }

impl GlMergeRequestHeader {
    pub fn new(id: impl Into<ElementId>, spec: GlMrSpec) -> Self { Self { id: id.into(), spec } }

    pub fn render(self, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let mut pills = div().flex().items_center().flex_wrap().gap(px(SpacingScale::S2))
            .child(GlBadge::new(ElementId::NamedChild(self.id.clone().into(), "st".into())).label(self.spec.state.label()).icon(self.spec.state.icon_name()).variant(self.spec.state.badge_variant()).render(cx));
        if self.spec.draft {
            pills = pills.child(GlBadge::new(ElementId::NamedChild(self.id.clone().into(), "drf".into())).label("Draft").variant(GlBadgeVariant::Neutral).render(cx));
        }
        pills = pills
            .child(div().font_family("GitLab Mono").text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child(format!("!{}", self.spec.iid)))
            .child(render_branch_badge(ElementId::NamedChild(self.id.clone().into(), "src".into()), self.spec.source_branch, cx))
            .child(GlIcon::new("arrow-right").size(GlIconSize::Px12).color(t.icon_subtle.hsla()).build(cx))
            .child(render_branch_badge(ElementId::NamedChild(self.id.clone().into(), "tgt".into()), self.spec.target_branch, cx));

        if self.spec.approvals_required > 0 || self.spec.approvals > 0 {
            let met = self.spec.approvals >= self.spec.approvals_required && self.spec.approvals > 0;
            let lbl = if self.spec.approvals_required > 0 {
                format!("{}/{} approved", self.spec.approvals, self.spec.approvals_required)
            } else {
                format!("{} approved", self.spec.approvals)
            };
            pills = pills.child(GlBadge::new(ElementId::NamedChild(self.id.clone().into(), "apv".into()))
                .label(lbl).icon("approval").variant(if met { GlBadgeVariant::Success } else { GlBadgeVariant::Neutral }).render(cx));
        }

        if !self.spec.reviewers.is_empty() {
            let avatars: Vec<GlAvatar> = self.spec.reviewers.into_iter().map(GlAvatar::new).collect();
            pills = pills.child(GlAvatarsInline::new(avatars).size(GlAvatarSize::Px24).max_visible(4).render(None, cx));
        }

        div().id(self.id).w_full().flex().flex_col().gap(px(SpacingScale::S2))
            .child(div().text_size(TypeScale::S600.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla())
                .child(if self.spec.draft { format!("Draft: {}", self.spec.title) } else { self.spec.title.to_string() }))
            .child(pills)
            .into_any_element()
    }
}

/// Compact Pajamas Merge Request Object card combining header, mini pipeline graph, and alerts.
pub struct GlMergeRequestCard { id: ElementId, spec: GlMrSpec }

impl GlMergeRequestCard {
    pub fn new(id: impl Into<ElementId>, spec: GlMrSpec) -> Self { Self { id: id.into(), spec } }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let has_conflicts = self.spec.has_conflicts;
        let creating = self.spec.pipeline_creating;
        let updated = self.spec.updated_label.clone();
        let stages = self.spec.pipeline_stages.clone();
        let hdr = GlMergeRequestHeader::new(ElementId::NamedChild(self.id.clone().into(), "hdr".into()), self.spec).render(cx);

        let mut card = div().id(self.id.clone()).w_full().p(px(SpacingScale::S4)).rounded(BorderRadius::Lg.px())
            .border_1().border_color(t.border_default.hsla()).bg(t.bg_default.hsla()).flex().flex_col().gap(px(SpacingScale::S3))
            .child(hdr);

        if !stages.is_empty() {
            card = card.child(div().flex().items_center().justify_between().gap(px(SpacingScale::S2))
                .child(GlMiniPipelineGraph::new(ElementId::NamedChild(self.id.clone().into(), "mp".into()), stages).render(cx))
                .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(updated)));
        } else {
            card = card.child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(updated));
        }
        if has_conflicts {
            card = card.child(GlAlert::new(ElementId::NamedChild(self.id.clone().into(), "conf".into()), "Merge conflicts must be resolved before merging.")
                .variant(GlAlertVariant::Warning).dismissible(false).render(window, cx));
        }
        if creating {
            card = card.child(GlAlert::new(ElementId::NamedChild(self.id.into(), "cre".into()), "Creating pipeline for the latest commit…")
                .variant(GlAlertVariant::Info).dismissible(false).render(window, cx));
        }
        card.into_any_element()
    }
}
