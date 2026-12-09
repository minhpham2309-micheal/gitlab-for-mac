//! Renderer for Pajamas `GlCollapsibleListbox`: scrollable `312px` list with scrims,
//! selected-item tokens, `16px` top-aligned check, `secondary_text`, and `GlLoadingIcon(Md)`.

use std::rc::Rc;

use gpui_kit::{
    base::Align,
    component::{input::{Input, InputState}, FocusableExt as _, Sizable as _},
    div, px, AnyElement, App, ElementId, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement as _, KeyDownEvent, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{GlAvatar, GlAvatarSize, GlButton, GlButtonSize, GlButtonVariant};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::base_dropdown::GlBaseDropdown;
use super::dropdown_colors::{
    menu_divider, menu_slot_box, scroll_scrim, section_header, GlDropdownColors, GlDropdownWidth,
};
use super::listbox::{GlListboxItem, GlListboxState};

type SelectCb = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;
type LoadMoreCb = Rc<dyn Fn(&mut Window, &mut App)>;

/// Pajamas searchable single/multi-select Combobox (`GlCollapsibleListbox`).
pub struct GlCollapsibleListbox {
    id: ElementId,
    state: Entity<GlListboxState>,
    placeholder: SharedString,
    empty_text: SharedString,
    search_input: Option<Entity<InputState>>,
    width: GlDropdownWidth,
    align: Align,
    focus_handle: Option<FocusHandle>,
    on_select: Option<SelectCb>,
    on_load_more: Option<LoadMoreCb>,
}

impl GlCollapsibleListbox {
    pub fn new(id: impl Into<ElementId>, state: Entity<GlListboxState>) -> Self {
        Self {
            id: id.into(), state, placeholder: "Select...".into(), empty_text: "No matching results".into(),
            search_input: None, width: GlDropdownWidth::Md, align: Align::Start,
            focus_handle: None, on_select: None, on_load_more: None,
        }
    }
    pub fn placeholder(mut self, p: impl Into<SharedString>) -> Self { self.placeholder = p.into(); self }
    pub fn empty_text(mut self, e: impl Into<SharedString>) -> Self { self.empty_text = e.into(); self }
    pub fn searchable(mut self, input: Entity<InputState>) -> Self { self.search_input = Some(input); self }
    pub fn width(mut self, w: GlDropdownWidth) -> Self { self.width = w; self }
    pub fn align(mut self, a: Align) -> Self { self.align = a; self }
    pub fn track_focus(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
    pub fn on_select(mut self, f: impl Fn(&[SharedString], &mut Window, &mut App) + 'static) -> Self { self.on_select = Some(Rc::new(f)); self }
    pub fn on_load_more(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self { self.on_load_more = Some(Rc::new(f)); self }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        if let Some(inp) = &self.search_input {
            let q = inp.read(cx).value().to_string();
            if self.state.read(cx).search_query != q { self.state.update(cx, |st, _| st.set_search_query(q)); }
        }
        let open = self.state.read(cx).open;
        let summary = self.state.read(cx).trigger_summary(&self.placeholder);
        let (st_open, st_keys, st_panel) = (self.state.clone(), self.state.clone(), self.state);
        let (search_inp, empty_text, on_sel, on_more, root_id) =
            (self.search_input, self.empty_text, self.on_select, self.on_load_more, self.id.clone());
        let (on_sel_keys, search_ref) = (on_sel.clone(), search_inp.clone());

        let mut base = GlBaseDropdown::new(self.id, open, summary).width(self.width).align(self.align)
            .on_open_change(move |next, _, cx| st_open.update(cx, |s, cx| { s.open = next; cx.notify(); }))
            .on_panel_key_down(move |ev: &KeyDownEvent, w, cx| {
                let m = &ev.keystroke.modifiers;
                if m.platform || m.control || m.alt { return; }
                let key = ev.keystroke.key.to_ascii_lowercase();
                let search_focused = search_ref.as_ref().is_some_and(|i| i.read(cx).focus_handle(cx).is_focused(w));
                if search_focused && matches!(key.as_str(), "space" | "home" | "end") { return; }
                if !matches!(key.as_str(), "up" | "arrowup" | "down" | "arrowdown" | "home" | "end" | "enter" | "space") {
                    return;
                }
                let committed = st_keys.update(cx, |s, cx| { let r = s.handle_key(&key); cx.notify(); r });
                if committed.is_some() && let Some(cb) = &on_sel_keys {
                    let vals = st_keys.read(cx).selected.clone();
                    cb(&vals, w, cx);
                }
                cx.stop_propagation();
            });
        if let Some(fh) = self.focus_handle { base = base.track_focus(fh); }

        base.panel(move |_window, cx| {
            let (colors, t) = (GlDropdownColors::resolve(cx.pajamas_is_dark()), cx.pajamas());
            let snap = st_panel.read(cx).clone();
            let groups = snap.filtered_groups();
            let mut col = div().flex().flex_col();

            if let Some(inp) = &search_inp {
                col = col.child(
                    div().px(px(SpacingScale::S3)).py(px(SpacingScale::S2))
                        .bg(colors.search_bg).border_b_1().border_color(colors.divider)
                        .flex().items_center().gap(px(SpacingScale::S2))
                        .child(GlIcon::new("search").size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx))
                        .child(div().flex_1().min_w_0().child(
                            Input::new(inp).appearance(false).bordered(false).focus_ring(false).px_0().small().cleanable(true),
                        )),
                );
            }
            if snap.multiple {
                let bulk_btn = |suffix: &'static str, label: &'static str, select: bool| {
                    let (st, cb) = (st_panel.clone(), on_sel.clone());
                    GlButton::new(ElementId::NamedChild(root_id.clone().into(), suffix.into()))
                        .label(label).variant(GlButtonVariant::Link).size(GlButtonSize::Small)
                        .on_click(move |_, w, cx| {
                            let v = st.update(cx, |s, cx| {
                                if select { s.select_all(); } else { s.clear_all(); }
                                cx.notify();
                                s.selected.clone()
                            });
                            if let Some(cb) = &cb { cb(&v, w, cx); }
                        }).render(cx)
                };
                col = col.child(
                    menu_slot_box(false, colors.divider).flex().items_center().justify_between()
                        .child(bulk_btn("sel-all", "Select all", true))
                        .child(bulk_btn("clr-all", "Clear all", false)),
                );
            }

            if snap.loading && groups.is_empty() {
                col = col.child(div().py(px(SpacingScale::S5)).flex().items_center().justify_center().child(
                    GlLoadingIcon::new(ElementId::NamedChild(root_id.clone().into(), "spin".into()))
                        .size(GlLoadingSize::Md).render(cx),
                ));
            } else if groups.is_empty() {
                col = col.child(
                    div().px(px(SpacingScale::S4)).py(px(SpacingScale::S4))
                        .text_size(TypeScale::S300.px()).text_color(t.text_subtle.hsla()).child(empty_text.clone()),
                );
            } else {
                let scrollable = groups.iter().map(|g| g.options.len()).sum::<usize>() > 8;
                if scrollable { col = col.child(scroll_scrim(true, colors.divider)); }
                let mut list = div().id(ElementId::NamedChild(root_id.clone().into(), "lb-list".into()))
                    .flex().flex_col().py(px(SpacingScale::S2)).max_h(px(312.0)).overflow_y_scroll();
                let mut flat_ix = 0usize;
                for (gix, grp) in groups.iter().enumerate() {
                    if gix > 0 { list = list.child(menu_divider(colors.divider)); }
                    if let Some(lbl) = &grp.label { list = list.child(section_header(lbl.clone(), colors.header_text)); }
                    for (iix, item) in grp.options.iter().enumerate() {
                        let (sel, hi) = (snap.is_selected(&item.value), flat_ix == snap.highlighted_index);
                        flat_ix += 1;
                        let oid = ElementId::NamedChild(root_id.clone().into(), format!("opt-{gix}-{iix}").into());
                        list = list.child(render_listbox_row(oid, item, (sel, hi), colors, (&st_panel, &on_sel), cx));
                    }
                }
                col = col.child(list);
                if scrollable { col = col.child(scroll_scrim(false, colors.divider)); }
            }

            if snap.has_more {
                let more_cb = on_more.clone();
                col = col.child(div().p(px(SpacingScale::S2)).border_t_1().border_color(colors.divider).flex().justify_center().child(
                    if snap.loading {
                        GlLoadingIcon::new(ElementId::NamedChild(root_id.clone().into(), "more-spin".into())).size(GlLoadingSize::Sm).render(cx)
                    } else {
                        GlButton::new(ElementId::NamedChild(root_id.clone().into(), "load-more".into()))
                            .label("Load more").variant(GlButtonVariant::Link).size(GlButtonSize::Small)
                            .on_click(move |_, w, cx| if let Some(cb) = &more_cb { cb(w, cx); }).render(cx)
                    },
                ));
            }
            col.into_any_element()
        }).render(window, cx)
    }
}

fn render_listbox_row(
    oid: ElementId, item: &GlListboxItem, (sel, hi): (bool, bool), colors: GlDropdownColors,
    (state, on_sel): (&Entity<GlListboxState>, &Option<SelectCb>), cx: &mut App,
) -> AnyElement {
    let t = cx.pajamas();
    let base_bg = if sel && hi && !item.disabled { Some(colors.selected_focus_bg) }
        else if sel { Some(colors.selected_bg) }
        else if hi && !item.disabled { Some(colors.item_focus_bg) }
        else { None };
    let hover_bg = if sel { colors.selected_hover_bg } else { colors.item_hover_bg };
    let mut row = div().id(oid).mx(px(SpacingScale::S1)).px(px(SpacingScale::S4)).py(px(SpacingScale::S3))
        .rounded(BorderRadius::Md.px()).flex().items_start().gap(px(SpacingScale::S2))
        .text_size(TypeScale::S300.px())
        .text_color(if item.disabled { colors.item_disabled_text } else { colors.item_text })
        .child(div().w(px(16.0)).pt(px(2.0)).flex_shrink_0().child(if sel {
            GlIcon::new("check").size(GlIconSize::Px16).color(colors.selected_indicator).build(cx).into_any_element()
        } else { div().into_any_element() }));
    if let Some(bg) = base_bg { row = row.bg(bg); }
    if let Some(av) = &item.avatar_label {
        row = row.child(div().pt(px(2.0)).child(GlAvatar::new(av.clone()).size(GlAvatarSize::Px16).render(None, cx)));
    } else if let Some(ic) = &item.icon {
        row = row.child(div().pt(px(2.0)).child(GlIcon::new(ic.clone()).size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx)));
    }
    let mut texts = div().flex_1().min_w_0().flex().flex_col().child(div().truncate().child(item.text.clone()));
    if let Some(sub) = &item.secondary_text {
        texts = texts.child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(sub.clone()));
    }
    row = row.child(texts);
    if !item.disabled {
        let (val, st_click, cb_click) = (item.value.clone(), state.clone(), on_sel.clone());
        row = row.cursor_pointer().hover(move |s| s.bg(hover_bg)).on_click(move |_, w, cx| {
            let v = st_click.update(cx, |s, cx| { s.toggle_value(&val); cx.notify(); s.selected.clone() });
            if let Some(cb) = &cb_click { cb(&v, w, cx); }
        });
    }
    row.into_any_element()
}
