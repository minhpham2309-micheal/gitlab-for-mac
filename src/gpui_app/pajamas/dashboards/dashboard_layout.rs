//! Pajamas `GlDashboardLayout` responsive 12-column grid wrapping `gpui_kit::component::grid_layout`.

use gpui_kit::{
    component::grid_layout::{grid_layout, GridArea, GridItem, GridLayoutState},
    div, px, rems, AnyElement, App, AppContext as _, Axis, ElementId, Entity,
    InteractiveElement as _, IntoElement, ParentElement as _, SharedString, Styled as _,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

/// Single tile placement + rendered panel content inside [`GlDashboardLayout`].
pub struct GlDashboardTile {
    pub id: SharedString,
    pub col: usize,
    pub row: usize,
    pub col_span: usize,
    pub row_span: usize,
    pub content: AnyElement,
}

impl GlDashboardTile {
    pub fn new(id: impl Into<SharedString>, col: usize, row: usize, col_span: usize, row_span: usize, content: impl IntoElement) -> Self {
        Self { id: id.into(), col, row, col_span: col_span.max(1), row_span: row_span.max(1), content: content.into_any_element() }
    }

    pub fn to_grid_area(&self) -> GridArea {
        GridArea::new(self.id.clone()).col(self.col).row(self.row).col_span(self.col_span).row_span(self.row_span)
    }
}

/// Pajamas 12-column dashboard grid wrapping `gpui_kit::component::grid_layout` with edit mode.
pub struct GlDashboardLayout {
    id: ElementId,
    title: Option<SharedString>,
    description: Option<SharedString>,
    state: Entity<GridLayoutState>,
    tiles: Vec<GlDashboardTile>,
    row_height_rems: f32,
}

impl GlDashboardLayout {
    /// Build a 12-column `GridLayoutState` initialized with the provided `areas`.
    pub fn new_state(areas: Vec<GridArea>, editable: bool, cx: &mut App) -> Entity<GridLayoutState> {
        cx.new(|cx| {
            GridLayoutState::new(cx)
                .cols(12)
                .compaction(Some(Axis::Vertical))
                .draggable(editable)
                .resizable(editable)
                .default_areas(areas)
        })
    }

    pub fn new(id: impl Into<ElementId>, state: Entity<GridLayoutState>, tiles: Vec<GlDashboardTile>) -> Self {
        Self { id: id.into(), title: None, description: None, state, tiles, row_height_rems: 8.0 }
    }
    pub fn title(mut self, t: impl Into<SharedString>) -> Self { self.title = Some(t.into()); self }
    pub fn description(mut self, d: impl Into<SharedString>) -> Self { self.description = Some(d.into()); self }
    pub fn row_height_rems(mut self, r: f32) -> Self { self.row_height_rems = r.max(3.0); self }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let mut grid = grid_layout(ElementId::NamedChild(self.id.clone().into(), "grid".into()), &self.state, cx)
            .row_height(rems(self.row_height_rems));
        for tile in self.tiles {
            grid = grid.item(
                GridItem::new(tile.id).rounded(BorderRadius::Lg.px()).child(tile.content),
            );
        }

        let mut wrap = div().id(self.id).w_full().flex().flex_col().gap(px(SpacingScale::S4));
        if self.title.is_some() || self.description.is_some() {
            let mut head = div().flex().flex_col().gap(px(SpacingScale::S1));
            if let Some(ttl) = self.title {
                head = head.child(div().text_size(TypeScale::S600.px()).font_weight(FontWeightToken::Bold.weight())
                    .text_color(t.text_heading.hsla()).child(ttl));
            }
            if let Some(desc) = self.description {
                head = head.child(div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child(desc));
            }
            wrap = wrap.child(head);
        }
        wrap.child(grid).into_any_element()
    }
}
