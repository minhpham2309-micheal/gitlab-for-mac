//! Pajamas `GlTableLite`: borderless horizontal-rule layout, `16px` (`gl-p-5`) default / `8px` (`gl-p-3`)
//! small density, `14px` text, top-aligned cells (`items_start`), `striped`, `caption`, and `24px` stacked gaps.

use gpui_kit::{
    div, prelude::FluentBuilder as _, px, AnyElement, App, Div, ElementId, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, SharedString, Styled as _,
};

use crate::gpui_app::pajamas::foundations::{FontWeightToken, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::{
    require_token_color, token_keys as k, ActivePajamasTokens as _, PajamasTokens,
};

/// Horizontal alignment for a [`GlTableColumn`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlTableAlign { #[default] Left, Center, Right }

/// Pajamas cell padding density (`Default = 16px` / `gl-p-5`, `Small = 8px` / `gl-p-3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlTableDensity { #[default] Default, Small }

impl GlTableDensity {
    pub const fn cell_padding_px(self) -> f32 {
        match self { Self::Default => SpacingScale::S5, Self::Small => SpacingScale::S3 }
    }
    pub const fn default_row_height_px(self) -> f32 {
        match self { Self::Default => 52.0, Self::Small => 36.0 }
    }
}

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

/// Resolved Pajamas `table.*` & `feedback.info.*` contextual tokens.
#[derive(Debug, Clone, Copy)]
pub struct GlTableColors {
    pub header_bg: Hsla,
    pub sticky_header_bg: Hsla,
    pub border: Hsla,
    pub row_hover_bg: Hsla,
    pub row_striped_bg: Hsla,
    pub row_selected_bg: Hsla,
    pub sorting_icon: Hsla,
    pub header_text: Hsla,
    pub cell_text: Hsla,
}

impl GlTableColors {
    pub fn resolve(dark: bool) -> Self {
        let t = PajamasTokens::for_mode(dark);
        Self {
            header_bg: gpui_kit::transparent_black(),
            sticky_header_bg: t.bg_default.hsla(),
            border: t.border_default.hsla(),
            row_hover_bg: require_token_color(k::TABLE_ROW_BACKGROUND_COLOR_HOVER, dark),
            row_striped_bg: t.bg_subtle.hsla(),
            row_selected_bg: require_token_color(k::FEEDBACK_INFO_BACKGROUND_COLOR, dark),
            sorting_icon: require_token_color(k::TABLE_SORTING_ICON_COLOR, dark),
            header_text: t.text_heading.hsla(),
            cell_text: t.text_default.hsla(),
        }
    }
}

/// Borderless Pajamas data table supporting `16px`/`8px` density, sticky header, striping,
/// caption, stacked narrow layout (`24px` gaps), hover, and empty slot.
pub struct GlTableLite {
    id: ElementId,
    columns: Vec<GlTableColumn>,
    rows: Vec<GlTableRow>,
    stacked: bool,
    striped: bool,
    sticky_header: bool,
    density: GlTableDensity,
    caption: Option<SharedString>,
    empty_slot: Option<AnyElement>,
}

impl GlTableLite {
    pub fn new(id: impl Into<ElementId>, columns: Vec<GlTableColumn>, rows: Vec<GlTableRow>) -> Self {
        Self {
            id: id.into(), columns, rows, stacked: false, striped: false, sticky_header: false,
            density: GlTableDensity::Default, caption: None, empty_slot: None,
        }
    }
    pub fn stacked(mut self, s: bool) -> Self { self.stacked = s; self }
    pub fn striped(mut self, s: bool) -> Self { self.striped = s; self }
    pub fn sticky_header(mut self, s: bool) -> Self { self.sticky_header = s; self }
    pub fn small(mut self, s: bool) -> Self {
        self.density = if s { GlTableDensity::Small } else { GlTableDensity::Default }; self
    }
    pub fn density(mut self, d: GlTableDensity) -> Self { self.density = d; self }
    pub fn caption(mut self, c: impl Into<SharedString>) -> Self { self.caption = Some(c.into()); self }
    pub fn empty(mut self, el: impl IntoElement) -> Self { self.empty_slot = Some(el.into_any_element()); self }

    pub fn render(self, cx: &App) -> AnyElement {
        let (c, t) = (GlTableColors::resolve(cx.pajamas_is_dark()), cx.pajamas());
        let pad = px(self.density.cell_padding_px());
        // Pajamas table.md:134 — borderless table (horizontal dividers only, zero outer frame).
        let mut box_el = div().id(self.id.clone()).w_full().flex().flex_col();

        if let Some(cap) = self.caption {
            box_el = box_el.child(render_caption(cap, pad, t.text_subtle.hsla()));
        }

        if !self.stacked {
            let hbg = if self.sticky_header { c.sticky_header_bg } else { c.header_bg };
            let mut hdr = div().w_full().flex().items_start().bg(hbg).border_b_1().border_color(c.border);
            for col in &self.columns {
                hdr = hdr.child(apply_col_layout(
                    div().p(pad).text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Bold.weight())
                        .text_color(c.header_text).flex().items_start().child(col.label.clone()),
                    col,
                ));
            }
            box_el = box_el.child(hdr);
        }

        if self.rows.is_empty() {
            let empty = self.empty_slot.unwrap_or_else(|| render_empty_default(t.text_subtle.hsla()));
            return box_el.child(empty).into_any_element();
        }

        if self.stacked {
            let mut stack = div().w_full().flex().flex_col().gap(px(SpacingScale::S6));
            for (rix, row) in self.rows.iter().enumerate() {
                let rid = ElementId::NamedChild(self.id.clone().into(), format!("r-{rix}").into());
                let mut card = div()
                    .id(rid).w_full().flex().flex_col().gap(px(SpacingScale::S2))
                    .py(px(SpacingScale::S5)).border_b_1().border_color(c.border)
                    .when(self.striped && rix % 2 == 1, |d| d.bg(c.row_striped_bg))
                    .hover(move |s| s.bg(c.row_hover_bg));
                for col in &self.columns {
                    card = card.child(
                        div().flex().items_start().justify_between().gap(px(SpacingScale::S4))
                            .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Bold.weight())
                                .text_color(c.header_text).child(col.label.clone()))
                            .child(div().text_size(TypeScale::S300.px()).text_color(c.cell_text)
                                .child(row.cell(&col.key).to_string())),
                    );
                }
                stack = stack.child(card);
            }
            return box_el.child(stack).into_any_element();
        }

        for (rix, row) in self.rows.iter().enumerate() {
            let rid = ElementId::NamedChild(self.id.clone().into(), format!("r-{rix}").into());
            let mut tr = div()
                .id(rid).w_full().flex().items_start().border_b_1().border_color(c.border)
                .when(self.striped && rix % 2 == 1, |d| d.bg(c.row_striped_bg))
                .hover(move |s| s.bg(c.row_hover_bg));
            for col in &self.columns {
                tr = tr.child(render_data_cell(row, col, pad, c.cell_text));
            }
            box_el = box_el.child(tr);
        }
        box_el.into_any_element()
    }
}

pub(super) fn render_caption(cap: SharedString, pad: Pixels, color: Hsla) -> Div {
    div().px(pad).py(px(SpacingScale::S3)).text_size(TypeScale::S300.px()).text_color(color).child(cap)
}

pub(super) fn render_empty_default(color: Hsla) -> AnyElement {
    div().p(px(SpacingScale::S5)).text_size(TypeScale::S300.px()).text_color(color)
        .child("There are no records to show").into_any_element()
}

pub(super) fn render_data_cell(row: &GlTableRow, col: &GlTableColumn, pad: Pixels, text_color: Hsla) -> Div {
    apply_col_layout(
        div().p(pad).text_size(TypeScale::S300.px()).text_color(text_color)
            .flex().items_start().truncate().child(row.cell(&col.key).to_string()),
        col,
    )
}

pub(crate) fn apply_col_layout(el: Div, col: &GlTableColumn) -> Div {
    let el = match col.width_px { Some(w) => el.w(px(w)).flex_shrink_0(), None => el.flex_1().min_w_0() };
    match col.align {
        GlTableAlign::Left => el.justify_start(),
        GlTableAlign::Center => el.justify_center(),
        GlTableAlign::Right => el.justify_end(),
    }
}
