use gpui_kit::{
    base::StyledExt as _,
    component::popover::PopoverState,
    component::ActiveTheme as _,
    div, px, rgb, AnyElement, App, Entity, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _,
};

use super::ref_switcher::OnSelectRef;

#[derive(Clone)]
pub(super) struct RefItem {
    pub label: String,
    pub value: String,
    pub is_default: bool,
    pub is_protected: bool,
    pub mono: bool,
}

#[derive(Clone, Copy)]
pub(super) struct RefPalette {
    pub fg: Hsla,
    pub muted: Hsla,
    pub border: Hsla,
    pub bg: Hsla,
    pub input_b: Hsla,
    pub hover_bg: Hsla,
    pub active_bg: Hsla,
    pub def_bg: Hsla,
    pub def_fg: Hsla,
    pub prot_bg: Hsla,
    pub prot_fg: Hsla,
    pub cnt_bg: Hsla,
    pub cnt_fg: Hsla,
}

impl RefPalette {
    pub(super) fn from_app(cx: &App) -> Self {
        let t = cx.theme();
        let dark = t.is_dark();
        Self {
            fg: t.foreground, muted: t.muted_foreground, border: t.border, bg: t.background,
            input_b: t.input, hover_bg: t.list_hover, active_bg: t.list_active,
            def_bg: if dark { rgb(0x63A6E9).into() } else { rgb(0xCBE2F9).into() },
            def_fg: if dark { rgb(0x0B192C).into() } else { rgb(0x0B5CAD).into() },
            prot_bg: if dark { rgb(0x89888D).into() } else { rgb(0xE4E4E7).into() },
            prot_fg: if dark { rgb(0x18171C).into() } else { rgb(0x3F3F46).into() },
            cnt_bg: if dark { rgb(0x525158).into() } else { rgb(0xE4E4E7).into() },
            cnt_fg: if dark { rgb(0xECECEF).into() } else { rgb(0x3F3F46).into() },
        }
    }
}

pub(super) fn display_ref_label(git_ref: &str) -> String {
    if git_ref.len() == 40 && git_ref.bytes().all(|b| b.is_ascii_hexdigit()) {
        git_ref[..8].to_string()
    } else {
        git_ref.to_string()
    }
}

pub(super) fn ref_badge(label: &'static str, bg: Hsla, fg: Hsla) -> impl IntoElement {
    div()
        .px_1p5().py(px(1.)).rounded_full().bg(bg)
        .text_size(px(11.)).font_medium().text_color(fg).flex_shrink_0()
        .child(label)
}

pub(super) fn section_header(title: &'static str, count: usize, p: RefPalette) -> impl IntoElement {
    div()
        .px_3().pb_1p5().flex().items_center().gap_1p5()
        .child(div().text_xs().font_semibold().text_color(p.fg).child(title))
        .child(
            div()
                .px_1p5().py(px(0.5)).rounded_full().bg(p.cnt_bg)
                .text_size(px(10.5)).font_medium().text_color(p.cnt_fg)
                .child(count.to_string()),
        )
}

pub(super) fn build_rows(
    id_prefix: &'static str,
    kind: &'static str,
    items: Vec<RefItem>,
    p: RefPalette,
    mono_font: SharedString,
    pop: Entity<PopoverState>,
    on_select: OnSelectRef,
) -> Vec<AnyElement> {
    items.into_iter().enumerate().map(|(ix, item)| {
        let (val, sel_cb, pop_item) = (item.value.clone(), on_select.clone(), pop.clone());
        let label_el = if item.mono {
            div().text_xs().font_family(mono_font.clone()).text_color(p.fg).truncate().child(item.label)
        } else {
            div().text_xs().text_color(p.fg).truncate().child(item.label)
        };
        div()
            .id(SharedString::from(format!("{id_prefix}-{kind}-{ix}")))
            .mx_1p5().px_2p5().py_1p5().rounded_md().cursor_pointer()
            .hover(move |s| s.bg(p.hover_bg))
            .flex().items_center().gap_1p5()
            .on_click(move |_, window, cx| {
                pop_item.update(cx, |st, cx| st.dismiss(window, cx));
                sel_cb(val.clone(), window, cx);
            })
            .child(label_el)
            .children(item.is_default.then(|| ref_badge("default", p.def_bg, p.def_fg)))
            .children(item.is_protected.then(|| ref_badge("protected", p.prot_bg, p.prot_fg)))
            .test_support()
            .into_any_element()
    }).collect()
}
