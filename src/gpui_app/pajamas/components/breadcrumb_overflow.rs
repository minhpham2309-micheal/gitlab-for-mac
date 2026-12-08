//! Breadcrumb leading overflow partitioning and deferred `ellipsis_h` disclosure menu.

use std::rc::Rc;

use gpui_kit::{
    base::{ElementExt as _, Placement, Positioner},
    deferred, div, px, AnyElement, App, Bounds, ClickEvent, ElementId, Entity,
    InteractiveElement as _, IntoElement as _, KeyDownEvent, MouseButton, MouseDownEvent,
    ParentElement as _, Pixels, Role, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FocusRing, GlIcon, GlIconSize, ShadowLevel, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::breadcrumb::GlBreadcrumbItem;
use super::{child_id, keyed_focus_handle};

pub(crate) type SelectCb = Rc<dyn Fn(&GlBreadcrumbItem, &ClickEvent, &mut Window, &mut App)>;

/// Indices partitioned into leading visible, collapsed overflow, and trailing visible segments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BreadcrumbPartition {
    pub leading: Vec<usize>,
    pub collapsed: Vec<usize>,
    pub trailing: Vec<usize>,
}

/// Partition breadcrumb items per Pajamas Web leading overflow (`... / tail`) when exceeding `max_visible`.
pub fn partition_breadcrumb(len: usize, max_visible: usize) -> BreadcrumbPartition {
    let cap = max_visible.max(2);
    if len <= cap {
        return BreadcrumbPartition {
            leading: (0..len).collect(),
            collapsed: Vec::new(),
            trailing: Vec::new(),
        };
    }
    let tail_start = len.saturating_sub(cap - 1);
    BreadcrumbPartition {
        leading: Vec::new(),
        collapsed: (0..tail_start).collect(),
        trailing: (tail_start..len).collect(),
    }
}

/// Render Pajamas `ellipsis_h` overflow trigger + deferred disclosure panel with Esc & outside-click dismiss.
pub(crate) fn render_overflow_disclosure(
    root_id: &ElementId,
    items: &[GlBreadcrumbItem],
    collapsed: &[usize],
    menu_state: &Entity<bool>,
    on_select: &Option<SelectCb>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let dark = cx.pajamas_is_dark();
    let t = cx.pajamas();
    let menu_open = *menu_state.read(cx);
    let trig_fh = keyed_focus_handle(root_id, "ov-trig-fh", None, window, cx);
    let panel_fh = keyed_focus_handle(root_id, "ov-panel-fh", None, window, cx);
    let bounds_st = window.use_keyed_state(child_id(root_id, "ov-bnd"), cx, |_, _| Bounds::<Pixels>::default());
    let trigger_bounds = *bounds_st.read(cx);

    let (st_toggle, st_key, bnd_cb, pfh_open, pfh_key) =
        (menu_state.clone(), menu_state.clone(), bounds_st.clone(), panel_fh.clone(), panel_fh.clone());
    let trigger = div()
        .id(child_id(root_id, "ellipsis-btn"))
        .role(Role::Button)
        .track_focus(&trig_fh)
        .aria_label("Show hidden breadcrumbs")
        .aria_expanded(menu_open)
        .size(px(24.0))
        .rounded(BorderRadius::Md.px())
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .hover(move |s| s.bg(t.bg_subtle.hsla()))
        .focus(move |s| s.shadow(FocusRing::shadows(dark)))
        .on_prepaint(move |b, _, cx| { bnd_cb.update(cx, |v, _| *v = b); })
        .on_click(move |_, w, cx| {
            let opened = st_toggle.update(cx, |open, cx| { *open = !*open; cx.notify(); *open });
            if opened { pfh_open.focus(w, cx); }
        })
        .on_key_down(move |ev: &KeyDownEvent, w, cx| {
            if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                let opened = st_key.update(cx, |open, cx| { *open = !*open; cx.notify(); *open });
                if opened { pfh_key.focus(w, cx); }
                cx.stop_propagation();
            }
        })
        .child(GlIcon::new("ellipsis_h").size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx));

    let mut slot = div().relative().child(trigger);
    if menu_open {
        let (st_out, st_esc, tfh_esc) = (menu_state.clone(), menu_state.clone(), trig_fh);
        let mut panel = div()
            .id(child_id(root_id, "ov-panel"))
            .track_focus(&panel_fh)
            .min_w(px(180.0))
            .p(px(SpacingScale::S2))
            .rounded(BorderRadius::Lg.px())
            .bg(t.bg_overlap.hsla())
            .border_1()
            .border_color(t.border_default.hsla())
            .shadow(ShadowLevel::Md.box_shadows(dark))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(move |ev: &MouseDownEvent, _, cx| {
                // Ignore clicks landing on the trigger itself so trigger's own toggle doesn't double-flip.
                if !trigger_bounds.contains(&ev.position) {
                    st_out.update(cx, |open, cx| { *open = false; cx.notify(); });
                }
            })
            .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                if ev.keystroke.key.eq_ignore_ascii_case("escape") {
                    st_esc.update(cx, |open, cx| { *open = false; cx.notify(); });
                    tfh_esc.focus(w, cx);
                    cx.stop_propagation();
                }
            })
            .flex()
            .flex_col()
            .gap(px(2.0));

        for &ix in collapsed {
            let item = items[ix].clone();
            let (cb, st_close) = (on_select.clone(), menu_state.clone());
            panel = panel.child(
                div()
                    .id(child_id(root_id, format!("ov-{ix}")))
                    .px(px(SpacingScale::S3))
                    .py(px(SpacingScale::S2))
                    .rounded(BorderRadius::Md.px())
                    .cursor_pointer()
                    .text_size(TypeScale::S300.px())
                    .text_color(t.text_default.hsla())
                    .hover(move |s| s.bg(t.bg_subtle.hsla()))
                    .child(item.text.clone())
                    .on_click(move |ev, w, cx| {
                        st_close.update(cx, |open, cx| { *open = false; cx.notify(); });
                        if let Some(cb) = &cb { cb(&item, ev, w, cx); }
                    }),
            );
        }
        let positioned = Positioner::side(trigger_bounds)
            .placement(Placement::Bottom)
            .offset(px(4.0))
            .child(panel);
        slot = slot.child(deferred(positioned).with_priority(100));
    }
    slot.into_any_element()
}
