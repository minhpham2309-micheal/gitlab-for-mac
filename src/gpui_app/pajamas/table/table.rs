//! Pajamas `GlTable` with sortable headers (`GlAnimatedSortIcon`), row selection,
//! busy `GlSkeletonLoader` rows, and `gpui_kit::component::v_virtual_list` scrolling.

use std::rc::Rc;

use gpui_kit::{
    component::v_virtual_list, div, prelude::FluentBuilder as _, px, size, AnyElement, App,
    Context, ElementId, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, Size, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::animated_icons::{AnimatedIconProps, GlAnimatedSortIcon};
use crate::gpui_app::pajamas::forms::GlFormCheckbox;
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::GlSkeletonLoader;
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::table_lite::{apply_col_layout, GlTableColors, GlTableColumn, GlTableRow};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlTableSelectionMode { #[default] None, Single, Multi }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlTableSort { pub column_key: SharedString, pub desc: bool }

/// Stateful sorting & row-selection model backing [`GlTable`].
#[derive(Debug, Clone, Default)]
pub struct GlTableState {
    pub columns: Vec<GlTableColumn>,
    pub rows: Vec<GlTableRow>,
    pub sort: Option<GlTableSort>,
    pub selection_mode: GlTableSelectionMode,
    pub selected_ids: Vec<SharedString>,
    pub busy: bool,
}

impl GlTableState {
    pub fn new(columns: Vec<GlTableColumn>, rows: Vec<GlTableRow>) -> Self {
        Self { columns, rows, sort: None, selection_mode: GlTableSelectionMode::None, selected_ids: Vec::new(), busy: false }
    }
    pub fn selection_mode(mut self, m: GlTableSelectionMode) -> Self { self.selection_mode = m; self }
    pub fn busy(mut self, b: bool) -> Self { self.busy = b; self }
    pub fn is_selected(&self, id: &str) -> bool { self.selected_ids.iter().any(|s| s.as_ref() == id) }

    pub fn toggle_sort(&mut self, column_key: &str) {
        if !self.columns.iter().any(|c| c.key.as_ref() == column_key && c.sortable) { return; }
        match &mut self.sort {
            Some(s) if s.column_key.as_ref() == column_key => s.desc = !s.desc,
            slot => *slot = Some(GlTableSort { column_key: column_key.to_string().into(), desc: false }),
        }
    }

    pub fn toggle_select(&mut self, row_id: &str) {
        match self.selection_mode {
            GlTableSelectionMode::None => {}
            GlTableSelectionMode::Single => {
                let already = self.is_selected(row_id);
                self.selected_ids.clear();
                if !already { self.selected_ids.push(row_id.to_string().into()); }
            }
            GlTableSelectionMode::Multi => {
                if let Some(p) = self.selected_ids.iter().position(|s| s.as_ref() == row_id) { self.selected_ids.remove(p); }
                else { self.selected_ids.push(row_id.to_string().into()); }
            }
        }
    }

    pub fn select_all(&mut self) {
        if self.selection_mode == GlTableSelectionMode::Multi {
            self.selected_ids = self.rows.iter().map(|r| r.id.clone()).collect();
        }
    }
    pub fn clear_selection(&mut self) { self.selected_ids.clear(); }

    pub fn sorted_indices(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.rows.len()).collect();
        if let Some(sort) = &self.sort {
            order.sort_by(|&a, &b| {
                let ord = self.rows[a].cell(&sort.column_key).cmp(self.rows[b].cell(&sort.column_key));
                if sort.desc { ord.reverse() } else { ord }
            });
        }
        order
    }
}

struct VirtualRowsView { table_id: ElementId, state: Entity<GlTableState>, row_height_px: f32 }

impl Render for VirtualRowsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let len = self.state.read(cx).rows.len();
        let sizes: Rc<Vec<Size<gpui_kit::Pixels>>> = Rc::new((0..len).map(|_| size(px(1200.0), px(self.row_height_px))).collect());
        let list_id = ElementId::NamedChild(self.table_id.clone().into(), "vrows".into());
        v_virtual_list(cx.entity().clone(), list_id, sizes, move |this, range, _, cx| {
            let c = GlTableColors::resolve(cx.pajamas_is_dark());
            let snap = this.state.read(cx).clone();
            let order = snap.sorted_indices();
            range.filter_map(|vis_ix| {
                let row = snap.rows.get(*order.get(vis_ix)?)?;
                let sel = snap.is_selected(&row.id);
                let rid = ElementId::NamedChild(this.table_id.clone().into(), format!("vr-{vis_ix}").into());
                let (st_click, row_id) = (this.state.clone(), row.id.clone());
                let selectable = snap.selection_mode != GlTableSelectionMode::None;
                let mut tr = div()
                    .id(rid.clone()).w_full().h(px(this.row_height_px)).flex().items_center()
                    .px(px(SpacingScale::S3)).border_b_1().border_color(c.border)
                    .when(sel, |d| d.bg(c.row_selected_bg))
                    .when(selectable, |d| d.cursor_pointer().hover(move |s| s.bg(c.row_hover_bg)));
                if snap.selection_mode == GlTableSelectionMode::Multi {
                    let (st_cb, cb_id) = (this.state.clone(), row.id.clone());
                    tr = tr.child(div().w(px(28.0)).flex_shrink_0().child(
                        GlFormCheckbox::new(ElementId::NamedChild(rid.into(), "chk".into()), "").checked(sel)
                            .on_change(move |_, _, cx| st_cb.update(cx, |s, cx| { s.toggle_select(&cb_id); cx.notify(); })).render(cx),
                    ));
                }
                for col in &snap.columns {
                    let cell = div().px(px(SpacingScale::S2)).text_size(TypeScale::S200.px()).text_color(c.cell_text)
                        .flex().items_center().truncate().child(row.cell(&col.key).to_string());
                    tr = tr.child(apply_col_layout(cell, col));
                }
                if selectable {
                    tr = tr.on_click(move |_, _, cx| st_click.update(cx, |s, cx| { s.toggle_select(&row_id); cx.notify(); }));
                }
                Some(tr)
            }).collect()
        })
        .size_full()
    }
}

/// Full Pajamas data table with sortable headers, row selection, busy skeleton, and virtualized body.
pub struct GlTable { id: ElementId, state: Entity<GlTableState>, row_height_px: f32, body_height_px: f32 }

impl GlTable {
    pub fn new(id: impl Into<ElementId>, state: Entity<GlTableState>) -> Self {
        Self { id: id.into(), state, row_height_px: 36.0, body_height_px: 260.0 }
    }
    pub fn row_height(mut self, h: f32) -> Self { self.row_height_px = h.max(24.0); self }
    pub fn body_height(mut self, h: f32) -> Self { self.body_height_px = h.max(80.0); self }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (c, t, snap) = (GlTableColors::resolve(cx.pajamas_is_dark()), cx.pajamas(), self.state.read(cx).clone());
        let mut hdr = div().w_full().flex().items_center().bg(c.header_bg).border_b_1()
            .border_color(c.border).px(px(SpacingScale::S3)).py(px(SpacingScale::S2));
        if snap.selection_mode == GlTableSelectionMode::Multi {
            let all_sel = !snap.rows.is_empty() && snap.selected_ids.len() == snap.rows.len();
            let st_all = self.state.clone();
            hdr = hdr.child(div().w(px(28.0)).flex_shrink_0().child(
                GlFormCheckbox::new(ElementId::NamedChild(self.id.clone().into(), "sel-all".into()), "").checked(all_sel)
                    .on_change(move |checked, _, cx| st_all.update(cx, |s, cx| {
                        if checked { s.select_all(); } else { s.clear_selection(); }
                        cx.notify();
                    })).render(cx),
            ));
        }
        for (cix, col) in snap.columns.iter().enumerate() {
            let mut hcell = div().px(px(SpacingScale::S2)).text_size(TypeScale::S200.px())
                .font_weight(FontWeightToken::Semibold.weight()).text_color(c.header_text)
                .flex().items_center().gap(px(SpacingScale::S1)).child(col.label.clone());
            if col.sortable {
                let desc = snap.sort.as_ref().is_some_and(|s| s.column_key == col.key && s.desc);
                let sid = ElementId::NamedChild(self.id.clone().into(), format!("sort-{cix}").into());
                hcell = hcell.child(GlAnimatedSortIcon::new(AnimatedIconProps::new(sid, desc).size(GlIconSize::Px12).color(t.icon_subtle.hsla())).render(window, cx));
            }
            let laid = apply_col_layout(hcell, col);
            let cell = if col.sortable {
                let (st_s, key) = (self.state.clone(), col.key.clone());
                div().id(ElementId::NamedChild(self.id.clone().into(), format!("hc-{cix}").into())).cursor_pointer().child(laid)
                    .on_click(move |_, _, cx| st_s.update(cx, |s, cx| { s.toggle_sort(&key); cx.notify(); })).into_any_element()
            } else { laid.into_any_element() };
            hdr = hdr.child(cell);
        }

        let body: AnyElement = if snap.busy {
            div().p(px(SpacingScale::S4)).child(GlSkeletonLoader::new(ElementId::NamedChild(self.id.clone().into(), "busy".into())).lines(4).render(cx)).into_any_element()
        } else {
            let (tid, st_v, rh) = (self.id.clone(), self.state, self.row_height_px);
            let vview = window.use_keyed_state(ElementId::NamedChild(self.id.clone().into(), "vview".into()), cx, |_, _| {
                VirtualRowsView { table_id: tid, state: st_v, row_height_px: rh }
            });
            div().w_full().h(px(self.body_height_px)).child(vview).into_any_element()
        };

        div().id(self.id).w_full().flex().flex_col().overflow_hidden().rounded(BorderRadius::Lg.px())
            .border_1().border_color(c.border).bg(t.bg_default.hsla()).child(hdr).child(body).into_any_element()
    }
}
