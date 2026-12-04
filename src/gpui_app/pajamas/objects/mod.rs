//! Pajamas Objects (3/3: Overview `GlObjectHeader`, Job, Merge Request).

pub mod job;
pub mod merge_request;

#[cfg(test)]
mod tests;

use gpui_kit::{
    div, px, AnyElement, App, ElementId, IntoElement as _, ParentElement as _, SharedString,
    Styled as _,
};

use crate::gpui_app::pajamas::components::{GlBadge, GlBadgeVariant};
use crate::gpui_app::pajamas::foundations::{FontWeightToken, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

pub use self::job::{GlJobObjectCard, GlJobRow, GlJobSpec, GlJobStatus, JobActions};
pub use self::merge_request::{GlMergeRequestCard, GlMergeRequestHeader, GlMrSpec, GlMrState};

/// Shared GitLab Pajamas object header convention (`design.gitlab.com/objects/overview`).
pub struct GlObjectHeader {
    id: ElementId,
    object_type: SharedString,
    reference: SharedString,
    title: SharedString,
    status: (SharedString, GlBadgeVariant),
}

impl GlObjectHeader {
    pub fn new(
        id: impl Into<ElementId>,
        object_type: impl Into<SharedString>,
        reference: impl Into<SharedString>,
        title: impl Into<SharedString>,
        status_label: impl Into<SharedString>,
        status_variant: GlBadgeVariant,
    ) -> Self {
        Self {
            id: id.into(), object_type: object_type.into(), reference: reference.into(),
            title: title.into(), status: (status_label.into(), status_variant),
        }
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        div().flex().items_center().flex_wrap().gap(px(SpacingScale::S2))
            .child(GlBadge::new(self.id).label(self.status.0).variant(self.status.1).render(cx))
            .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(self.object_type))
            .child(div().font_family("GitLab Mono").text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child(self.reference))
            .child(div().text_size(TypeScale::S400.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child(self.title))
            .into_any_element()
    }
}
