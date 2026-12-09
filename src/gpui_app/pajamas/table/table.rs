//! Borderless Pajamas `GlTable` with sortable headers (null-last sorting), indeterminate
//! multi-select, `GlLoadingIcon(Lg)` busy default, and `v_virtual_list` body.

use std::cmp::Ordering;
use std::rc::Rc;

use gpui_kit::{
    component::v_virtual_list, div, prelude::FluentBuilder as _, px, size, AnyElement, App,
    Context, ElementId, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, Size, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::forms::GlFormCheckbox;
use crate::gpui_app::pajamas::foundations::SpacingScale;
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::table_header::{render_table_header, TableHeaderStyle};
use super::table_lite::{
    render_caption, render_data_cell, render_empty_default, GlTableColors, GlTableColumn,
    GlTableDensity, GlTableRow,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlTableSelectionMode { #[default] None, Single, Multi }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlTableSort { pub column_key: SharedString, pub desc: bool }

/// Stateful sorting (null/empty values always last) & row-selection model backing [`GlTable`].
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

    /// Count currently-present rows whose IDs are in `selected_ids`.
    pub fn selected_row_count(&self) -> usize {
        self.rows.iter().filter(|r| self.is_selected(&r.id)).count()
    }

    /// Returns `true` when some (but not all) rows are selected in multi-select mode.
    pub fn is_selection_indeterminate(&self) -> bool {
        let count = self.selected_row_count();
        count > 0 && count < self.rows.len()
    }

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

    /// Sort row indices with empty/null cells always placed last (both ascending and descending).
    pub fn sorted_indices(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.rows.len()).collect();
        let Some(sort) = &self.sort else { return order; };
        order.sort_by(|&a, &b| {
            let (va, vb) = (self.rows[a].cell(&sort.column_key).trim(), self.rows[b].cell(&sort.column_key).trim());
            match (va.is_empty(), vb.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => if sort.desc { vb.cmp(va) } else { va.cmp(vb) },
            }
        });
        order
    }
}

struct VirtualRowsView {
    table_id: ElementId,
    state: Entity<GlTableState>,
    row_height_px: f32,
    density: GlTableDensity,
    striped: bool,
}

impl Render for VirtualRowsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let len = self.state.read(cx).rows.len();
        let sizes: Rc<Vec<Size<gpui_kit::Pixels>>> = Rc::new((0..len).map(|_| size(px(1200.0), px(self.row_height_px))).collect());
        let list_id = ElementId::NamedChild(self.table_id.clone().into(), "vrows".into());
        v_virtual_list(cx.entity().clone(), list_id, sizes, move |this, range, _, cx| {
            let c = GlTableColors::resolve(cx.pajamas_is_dark());
            let snap = this.state.read(cx).clone();
            let order = snap.sorted_indices();
            let pad = px(this.density.cell_padding_px());
            range.filter_map(|vis_ix| {
                let row = snap.rows.get(*order.get(vis_ix)?)?;
                let sel = snap.is_selected(&row.id);
                let rid = ElementId::NamedChild(this.table_id.clone().into(), format!("vr-{vis_ix}").into());
                let (st_click, row_id) = (this.state.clone(), row.id.clone());
                let selectable = snap.selection_mode != GlTableSelectionMode::None;
                let mut tr = div()
                    .id(rid.clone()).w_full().min_h(px(this.row_height_px)).flex().items_start()
                    .border_b_1().border_color(c.border)
                    .when(this.striped && !sel && vis_ix % 2 == 1, |d| d.bg(c.row_striped_bg))
                    .when(sel, |d| d.bg(c.row_selected_bg))
                    .when(selectable, |d| d.cursor_pointer())
                    .when(!sel, |d| d.hover(move |s| s.bg(c.row_hover_bg)));
                if snap.selection_mode == GlTableSelectionMode::Multi {
                    let (st_cb, cb_id) = (this.state.clone(), row.id.clone());
                    // Stop MouseUp propagation so clicking the row checkbox never double-toggles via `tr.on_click`.
                    tr = tr.child(
                        div().p(pad).w(px(48.0)).flex_shrink_0().flex().items_start()
                            .on_mouse_up(gpui_kit::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .child(
                                GlFormCheckbox::new(ElementId::NamedChild(rid.into(), "chk".into()), "").checked(sel)
                                    .on_change(move |_, _, cx| {
                                        cx.stop_propagation();
                                        st_cb.update(cx, |s, cx| { s.toggle_select(&cb_id); cx.notify(); });
                                    }).render(cx),
                            ),
                    );
                }
                for col in &snap.columns {
                    tr = tr.child(render_data_cell(row, col, pad, c.cell_text));
                }
                if selectable {
                    tr = tr.on_click(move |_, _, cx| st_click.update(cx, |s, cx| { s.toggle_select(&row_id); cx.notify(); }));
                }
                Some(tr)
            }).collect()
        }).size_full()
    }
}

/// Full borderless Pajamas data table (`16px`/`8px` density, sort, selection, busy spinner, virtual body).
pub struct GlTable {
    id: ElementId,
    state: Entity<GlTableState>,
    row_height_px: Option<f32>,
    body_height_px: f32,
    density: GlTableDensity,
    striped: bool,
    sticky_header: bool,
    caption: Option<SharedString>,
    empty_slot: Option<AnyElement>,
    busy_slot: Option<AnyElement>,
}

impl GlTable {
    pub fn new(id: impl Into<ElementId>, state: Entity<GlTableState>) -> Self {
        Self {
            id: id.into(), state, row_height_px: None, body_height_px: 260.0,
            density: GlTableDensity::Default, striped: false, sticky_header: false,
            caption: None, empty_slot: None, busy_slot: None,
        }
    }
    pub fn row_height(mut self, h: f32) -> Self { self.row_height_px = Some(h.max(24.0)); self }
    pub fn body_height(mut self, h: f32) -> Self { self.body_height_px = h.max(80.0); self }
    pub fn small(mut self, s: bool) -> Self {
        self.density = if s { GlTableDensity::Small } else { GlTableDensity::Default }; self
    }
    pub fn density(mut self, d: GlTableDensity) -> Self { self.density = d; self }
    pub fn striped(mut self, s: bool) -> Self { self.striped = s; self }
    pub fn sticky_header(mut self, s: bool) -> Self { self.sticky_header = s; self }
    pub fn caption(mut self, c: impl Into<SharedString>) -> Self { self.caption = Some(c.into()); self }
    pub fn empty(mut self, el: impl IntoElement) -> Self { self.empty_slot = Some(el.into_any_element()); self }
    pub fn busy_slot(mut self, el: impl IntoElement) -> Self { self.busy_slot = Some(el.into_any_element()); self }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (c, t, snap) = (GlTableColors::resolve(cx.pajamas_is_dark()), cx.pajamas(), self.state.read(cx).clone());
        let hdr = render_table_header(
            &self.id, &self.state, &snap,
            TableHeaderStyle { colors: c, density: self.density, sticky_header: self.sticky_header },
            window, cx,
        );
        let rh = self.row_height_px.unwrap_or_else(|| self.density.default_row_height_px());

        let body: AnyElement = if snap.busy {
            self.busy_slot.unwrap_or_else(|| {
                div().py(px(SpacingScale::S6)).flex().items_center().justify_center().child(
                    GlLoadingIcon::new(ElementId::NamedChild(self.id.clone().into(), "busy".into()))
                        .size(GlLoadingSize::Lg).render(cx),
                ).into_any_element()
            })
        } else if snap.rows.is_empty() {
            self.empty_slot.unwrap_or_else(|| render_empty_default(t.text_subtle.hsla()))
        } else {
            let (tid, st_v, dens, strip) = (self.id.clone(), self.state, self.density, self.striped);
            let st_sync = st_v.clone();
            let vview = window.use_keyed_state(ElementId::NamedChild(self.id.clone().into(), "vview".into()), cx, |_, _| {
                VirtualRowsView { table_id: tid, state: st_v, row_height_px: rh, density: dens, striped: strip }
            });
            vview.update(cx, |v, _| { v.state = st_sync; v.row_height_px = rh; v.density = dens; v.striped = strip; });
            div().w_full().h(px(self.body_height_px)).child(vview).into_any_element()
        };

        // Pajamas table.md:134 — borderless table (zero outer border or frame).
        let mut root = div().id(self.id).w_full().flex().flex_col();
        if let Some(cap) = self.caption {
            root = root.child(render_caption(cap, px(self.density.cell_padding_px()), t.text_subtle.hsla()));
        }
        root.child(hdr).child(body).into_any_element()
    }
}
