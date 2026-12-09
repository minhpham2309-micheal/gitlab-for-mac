//! Sortable & selectable header row renderer for [`super::GlTable`].

use gpui_kit::{
    div, px, AnyElement, App, ElementId, Entity, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::animated_icons::{AnimatedIconProps, GlAnimatedSortIcon};
use crate::gpui_app::pajamas::forms::GlFormCheckbox;
use crate::gpui_app::pajamas::foundations::{FontWeightToken, GlIconSize, SpacingScale, TypeScale};

use super::table::{GlTableSelectionMode, GlTableState};
use super::table_lite::{apply_col_layout, GlTableColors, GlTableDensity};

pub(super) struct TableHeaderStyle {
    pub colors: GlTableColors,
    pub density: GlTableDensity,
    pub sticky_header: bool,
}

/// Render the borderless Pajamas table header row with indeterminate select-all and hover/active sort icons.
pub(super) fn render_table_header(
    table_id: &ElementId,
    state: &Entity<GlTableState>,
    snap: &GlTableState,
    style: TableHeaderStyle,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let TableHeaderStyle { colors, density, sticky_header } = style;
    let pad = px(density.cell_padding_px());
    let hbg = if sticky_header { colors.sticky_header_bg } else { colors.header_bg };
    let mut hdr = div().w_full().flex().items_start().bg(hbg).border_b_1().border_color(colors.border);

    if snap.selection_mode == GlTableSelectionMode::Multi {
        let all_sel = !snap.rows.is_empty() && snap.selected_row_count() == snap.rows.len();
        let indet = snap.is_selection_indeterminate();
        let st_all = state.clone();
        hdr = hdr.child(
            div().p(pad).w(px(48.0)).flex_shrink_0().flex().items_start().child(
                GlFormCheckbox::new(ElementId::NamedChild(table_id.clone().into(), "sel-all".into()), "")
                    .checked(all_sel)
                    .indeterminate(indet)
                    .on_change(move |checked, _, cx| {
                        st_all.update(cx, |s, cx| {
                            if checked { s.select_all(); } else { s.clear_selection(); }
                            cx.notify();
                        });
                    })
                    .render(cx),
            ),
        );
    }

    for (cix, col) in snap.columns.iter().enumerate() {
        let is_active = snap.sort.as_ref().is_some_and(|s| s.column_key == col.key);
        let desc = snap.sort.as_ref().is_some_and(|s| s.column_key == col.key && s.desc);
        let group_name: SharedString = format!("gl-th-{cix}").into();

        // Apply `apply_col_layout` on the direct flex item so sortable headers align identically with data cells.
        let mut hcell = apply_col_layout(
            div()
                .p(pad)
                .text_size(TypeScale::S300.px())
                .font_weight(FontWeightToken::Bold.weight())
                .text_color(colors.header_text)
                .flex()
                .items_start()
                .gap(px(SpacingScale::S2))
                .child(col.label.clone()),
            col,
        );

        let cell = if col.sortable {
            let sid = ElementId::NamedChild(table_id.clone().into(), format!("sort-{cix}").into());
            let sort_icon = GlAnimatedSortIcon::new(
                AnimatedIconProps::new(sid, desc).size(GlIconSize::Px16).color(colors.sorting_icon),
            )
            .render(window, cx);
            hcell = hcell.child(
                div()
                    .pt(px(2.0))
                    .opacity(if is_active { 1.0 } else { 0.0 })
                    .group_hover(group_name.clone(), |s| s.opacity(1.0))
                    .child(sort_icon),
            );
            let (st_s, key) = (state.clone(), col.key.clone());
            hcell
                .id(ElementId::NamedChild(table_id.clone().into(), format!("hc-{cix}").into()))
                .group(group_name)
                .cursor_pointer()
                .on_click(move |_, _, cx| st_s.update(cx, |s, cx| { s.toggle_sort(&key); cx.notify(); }))
                .into_any_element()
        } else {
            hcell.into_any_element()
        };
        hdr = hdr.child(cell);
    }
    hdr.into_any_element()
}
