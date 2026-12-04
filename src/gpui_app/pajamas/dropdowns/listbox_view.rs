//! Renderer for Pajamas `GlCollapsibleListbox` (Combobox) with search, bulk actions & load-more.

use std::rc::Rc;

use gpui_kit::{
    base::Align,
    component::{input::{Input, InputState}, Sizable as _},
    div, prelude::FluentBuilder as _, px, AnyElement, App, ElementId, Entity, FocusHandle,
    InteractiveElement as _, IntoElement as _, KeyDownEvent, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{GlAvatar, GlAvatarSize, GlButton, GlButtonSize, GlButtonVariant};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::loading::{GlLoadingIcon, GlLoadingSize, GlSkeletonLoader};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

use super::base_dropdown::{GlBaseDropdown, GlDropdownColors, GlDropdownWidth};
use super::listbox::GlListboxState;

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
    pub fn on_select(mut self, f: impl Fn(&[SharedString], &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(f)); self
    }
    pub fn on_load_more(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_load_more = Some(Rc::new(f)); self
    }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        if let Some(inp) = &self.search_input {
            let q = inp.read(cx).value().to_string();
            if self.state.read(cx).search_query != q { self.state.update(cx, |st, _| st.set_search_query(q)); }
        }
        let open = self.state.read(cx).open;
        let summary = self.state.read(cx).trigger_summary(&self.placeholder);
        let (st_open, st_panel) = (self.state.clone(), self.state);
        let (search_inp, empty_text, on_sel, on_more, root_id) =
            (self.search_input, self.empty_text, self.on_select, self.on_load_more, self.id.clone());

        let mut base = GlBaseDropdown::new(self.id, open, summary).width(self.width).align(self.align)
            .on_open_change(move |next, _, cx| st_open.update(cx, |s, cx| { s.open = next; cx.notify(); }));
        if let Some(fh) = self.focus_handle { base = base.track_focus(fh); }

        base.panel(move |_window, cx| {
            let colors = GlDropdownColors::resolve(cx.pajamas_is_dark());
            let t = cx.pajamas();
            let snap = st_panel.read(cx).clone();
            let groups = snap.filtered_groups();
            let (st_keys, on_sel_keys) = (st_panel.clone(), on_sel.clone());

            let mut col = div().flex().flex_col().max_h(px(320.0)).overflow_hidden().on_key_down(move |ev: &KeyDownEvent, w, cx| {
                let key = ev.keystroke.key.to_ascii_lowercase();
                let committed = st_keys.update(cx, |s, cx| { let r = s.handle_key(&key); cx.notify(); r });
                if committed.is_some() && let Some(cb) = &on_sel_keys {
                    let vals = st_keys.read(cx).selected.clone();
                    cb(&vals, w, cx);
                }
                if matches!(key.as_str(), "up" | "arrowup" | "down" | "arrowdown" | "enter") { cx.stop_propagation(); }
            });

            if let Some(inp) = &search_inp {
                col = col.child(div().p(px(SpacingScale::S2)).border_b_1().border_color(colors.divider).child(Input::new(inp).small().cleanable(true)));
            }
            if snap.multiple {
                let (st_all, st_clr, cb_all, cb_clr) = (st_panel.clone(), st_panel.clone(), on_sel.clone(), on_sel.clone());
                col = col.child(
                    div().px(px(SpacingScale::S3)).py(px(SpacingScale::S1)).border_b_1().border_color(colors.divider)
                        .flex().items_center().justify_between()
                        .child(GlButton::new(ElementId::NamedChild(root_id.clone().into(), "sel-all".into()))
                            .label("Select all").variant(GlButtonVariant::Link).size(GlButtonSize::Small)
                            .on_click(move |_, w, cx| {
                                let v = st_all.update(cx, |s, cx| { s.select_all(); cx.notify(); s.selected.clone() });
                                if let Some(cb) = &cb_all { cb(&v, w, cx); }
                            }).render(cx))
                        .child(GlButton::new(ElementId::NamedChild(root_id.clone().into(), "clr-all".into()))
                            .label("Clear all").variant(GlButtonVariant::Link).size(GlButtonSize::Small)
                            .on_click(move |_, w, cx| {
                                let v = st_clr.update(cx, |s, cx| { s.clear_all(); cx.notify(); s.selected.clone() });
                                if let Some(cb) = &cb_clr { cb(&v, w, cx); }
                            }).render(cx)),
                );
            }

            if snap.loading && groups.is_empty() {
                col = col.child(div().p(px(SpacingScale::S3)).child(
                    GlSkeletonLoader::new(ElementId::NamedChild(root_id.clone().into(), "skel".into())).lines(3).render(cx),
                ));
            } else if groups.is_empty() {
                col = col.child(div().px(px(SpacingScale::S3)).py(px(SpacingScale::S4)).text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child(empty_text.clone()));
            } else {
                let mut flat_ix = 0usize;
                for (gix, grp) in groups.iter().enumerate() {
                    if let Some(lbl) = &grp.label {
                        col = col.child(
                            div().px(px(SpacingScale::S3)).py(px(SpacingScale::S1)).text_size(TypeScale::S100.px())
                                .font_weight(FontWeightToken::Semibold.weight()).text_color(colors.header_text).child(lbl.clone()),
                        );
                    }
                    for (iix, item) in grp.options.iter().enumerate() {
                        let (sel, hi) = (snap.is_selected(&item.value), flat_ix == snap.highlighted_index);
                        flat_ix += 1;
                        let oid = ElementId::NamedChild(root_id.clone().into(), format!("opt-{gix}-{iix}").into());
                        let (val, st_click, cb_click) = (item.value.clone(), st_panel.clone(), on_sel.clone());
                        let mut row = div()
                            .id(oid).mx(px(SpacingScale::S1)).px(px(SpacingScale::S3)).py(px(SpacingScale::S2))
                            .rounded(BorderRadius::Md.px()).flex().items_center().gap(px(SpacingScale::S2))
                            .text_size(TypeScale::S300.px())
                            .text_color(if item.disabled { t.text_disabled.hsla() } else { colors.item_text })
                            .when(hi, |d| d.bg(colors.item_hover_bg))
                            .child(div().w(px(14.0)).child(if sel {
                                GlIcon::new("check").size(GlIconSize::Px12).color(t.btn_confirm_bg.hsla()).build(cx).into_any_element()
                            } else { div().into_any_element() }));
                        if let Some(av) = &item.avatar_label { row = row.child(GlAvatar::new(av.clone()).size(GlAvatarSize::Px16).render(None, cx)); }
                        else if let Some(ic) = &item.icon { row = row.child(GlIcon::new(ic.clone()).size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx)); }
                        row = row.child(div().flex_1().truncate().child(item.text.clone()));
                        if !item.disabled {
                            row = row.cursor_pointer().hover(move |s| s.bg(colors.item_hover_bg)).on_click(move |_, w, cx| {
                                let v = st_click.update(cx, |s, cx| { s.toggle_value(&val); cx.notify(); s.selected.clone() });
                                if let Some(cb) = &cb_click { cb(&v, w, cx); }
                            });
                        }
                        col = col.child(row);
                    }
                }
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
        })
        .render(window, cx)
    }
}
