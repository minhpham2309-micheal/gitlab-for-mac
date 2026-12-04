//! Pajamas `GlTableLite` (columns, sticky header, stacked narrow layout, hover, empty slot).

use gpui_kit::{
    div, px, AnyElement, App, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{token_color, ActivePajamasTokens as _, PajamasTokens};

/// Horizontal alignment for a [`GlTableColumn`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlTableAlign { #[default] Left, Center, Right }

/// Column definition shared by [`GlTableLite`] and [`super::table::GlTable`].
#[derive(Debug, Clone, PartialEq)]
pub struct GlTableColumn {
    pub key: SharedString,
    pub label: SharedString,
    pub sortable: bool,
    pub width_px: Option<f32>,
    pub align: GlTableAlign,
}

impl GlTableColumn {
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self { key: key.into(), label: label.into(), sortable: false, width_px: None, align: GlTableAlign::Left }
    }
    pub fn sortable(mut self, s: bool) -> Self { self.sortable = s; self }
    pub fn width_px(mut self, w: f32) -> Self { self.width_px = Some(w); self }
    pub fn align(mut self, a: GlTableAlign) -> Self { self.align = a; self }
}

/// Row payload carrying string cell values indexed by column key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlTableRow {
    pub id: SharedString,
    pub cells: Vec<(SharedString, SharedString)>,
}

impl GlTableRow {
    pub fn new(id: impl Into<SharedString>, cells: Vec<(SharedString, SharedString)>) -> Self {
        Self { id: id.into(), cells }
    }
    pub fn cell(&self, key: &str) -> &str {
        self.cells.iter().find(|(k, _)| k.as_ref() == key).map(|(_, v)| v.as_ref()).unwrap_or("")
    }
}

/// Resolved Pajamas `table.*` contextual tokens.
#[derive(Debug, Clone, Copy)]
pub struct GlTableColors {
    pub header_bg: Hsla,
    pub border: Hsla,
    pub row_hover_bg: Hsla,
    pub row_selected_bg: Hsla,
    pub header_text: Hsla,
    pub cell_text: Hsla,
}

impl GlTableColors {
    pub fn resolve(dark: bool) -> Self {
        let t = PajamasTokens::for_mode(dark);
        let tk = |k: &str, fb: Hsla| token_color(k, dark).unwrap_or(fb);
        Self {
            header_bg: tk("table.header.background.color", t.bg_subtle.hsla()),
            border: tk("table.border.color", t.border_default.hsla()),
            row_hover_bg: tk("table.row.background.color.hover", t.bg_subtle.hsla()),
            row_selected_bg: tk("status.info.background.color", t.status_info_bg.hsla()),
            header_text: t.text_heading.hsla(),
            cell_text: t.text_default.hsla(),
        }
    }
}

/// Lightweight Pajamas data table supporting sticky header, stacked narrow layout, and empty slot.
pub struct GlTableLite {
    id: ElementId,
    columns: Vec<GlTableColumn>,
    rows: Vec<GlTableRow>,
    stacked: bool,
    empty_slot: Option<AnyElement>,
}

impl GlTableLite {
    pub fn new(id: impl Into<ElementId>, columns: Vec<GlTableColumn>, rows: Vec<GlTableRow>) -> Self {
        Self { id: id.into(), columns, rows, stacked: false, empty_slot: None }
    }
    pub fn stacked(mut self, s: bool) -> Self { self.stacked = s; self }
    pub fn empty(mut self, el: impl IntoElement) -> Self { self.empty_slot = Some(el.into_any_element()); self }

    pub fn render(self, cx: &App) -> AnyElement {
        let c = GlTableColors::resolve(cx.pajamas_is_dark());
        let t = cx.pajamas();
        let mut box_el = div()
            .id(self.id.clone()).w_full().flex().flex_col().overflow_hidden()
            .rounded(BorderRadius::Lg.px()).border_1().border_color(c.border).bg(t.bg_default.hsla());

        if !self.stacked {
            let mut hdr = div()
                .w_full().flex().items_center().bg(c.header_bg).border_b_1().border_color(c.border)
                .px(px(SpacingScale::S3)).py(px(SpacingScale::S2));
            for col in &self.columns {
                let mut cell = div()
                    .px(px(SpacingScale::S2)).text_size(TypeScale::S200.px())
                    .font_weight(FontWeightToken::Semibold.weight()).text_color(c.header_text)
                    .flex().items_center().child(col.label.clone());
                cell = apply_col_layout(cell, col);
                hdr = hdr.child(cell);
            }
            box_el = box_el.child(hdr);
        }

        if self.rows.is_empty() {
            let empty = self.empty_slot.unwrap_or_else(|| {
                div().p(px(SpacingScale::S5)).text_size(TypeScale::S200.px())
                    .text_color(t.text_subtle.hsla()).child("No records found").into_any_element()
            });
            return box_el.child(empty).into_any_element();
        }

        for (rix, row) in self.rows.iter().enumerate() {
            let rid = ElementId::NamedChild(self.id.clone().into(), format!("r-{rix}").into());
            if self.stacked {
                let mut card = div()
                    .id(rid).w_full().flex().flex_col().gap(px(SpacingScale::S1))
                    .px(px(SpacingScale::S3)).py(px(SpacingScale::S3))
                    .border_b_1().border_color(c.border).hover(move |s| s.bg(c.row_hover_bg));
                for col in &self.columns {
                    card = card.child(
                        div().flex().items_center().justify_between().gap(px(SpacingScale::S2))
                            .child(div().text_size(TypeScale::S100.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_subtle.hsla()).child(col.label.clone()))
                            .child(div().text_size(TypeScale::S200.px()).text_color(c.cell_text).child(row.cell(&col.key).to_string())),
                    );
                }
                box_el = box_el.child(card);
            } else {
                let mut tr = div()
                    .id(rid).w_full().flex().items_center()
                    .px(px(SpacingScale::S3)).py(px(SpacingScale::S2))
                    .border_b_1().border_color(c.border).hover(move |s| s.bg(c.row_hover_bg));
                for col in &self.columns {
                    let mut cell = div()
                        .px(px(SpacingScale::S2)).text_size(TypeScale::S200.px()).text_color(c.cell_text)
                        .flex().items_center().truncate().child(row.cell(&col.key).to_string());
                    cell = apply_col_layout(cell, col);
                    tr = tr.child(cell);
                }
                box_el = box_el.child(tr);
            }
        }
        box_el.into_any_element()
    }
}

pub(crate) fn apply_col_layout(el: gpui_kit::Div, col: &GlTableColumn) -> gpui_kit::Div {
    let el = match col.width_px { Some(w) => el.w(px(w)).flex_shrink_0(), None => el.flex_1().min_w_0() };
    match col.align {
        GlTableAlign::Left => el.justify_start(),
        GlTableAlign::Center => el.justify_center(),
        GlTableAlign::Right => el.justify_end(),
    }
}
