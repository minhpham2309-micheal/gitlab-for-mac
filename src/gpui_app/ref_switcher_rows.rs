use gpui_kit::{
    component::popover::PopoverState,
    div, AnyElement, App, ClipboardItem, Entity, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window,
};

use super::pajamas::{
    components::{GlBadge, GlBadgeVariant, GlButton, GlButtonCategory, GlButtonSize, GlTooltip},
    foundations::{BorderRadius, FontWeightToken, GlIcon, GlIconSize, TypeScale},
    tokens::{require_token_color, token_keys as k, ActivePajamasTokens as _},
};
use super::ref_switcher::{OnCopyRef, OnSelectRef};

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
}

impl RefPalette {
    pub(super) fn from_app(cx: &App) -> Self {
        let dark = cx.pajamas_is_dark();
        let t = cx.pajamas();
        Self {
            fg: t.text_default.hsla(),
            muted: t.text_subtle.hsla(),
            border: t.border_subtle.hsla(),
            bg: t.bg_default.hsla(),
            input_b: t.control_border.hsla(),
            hover_bg: require_token_color(k::DROPDOWN_OPTION_BACKGROUND_COLOR_UNSELECTED_HOVER, dark),
            active_bg: require_token_color(k::DROPDOWN_OPTION_BACKGROUND_COLOR_SELECTED_DEFAULT, dark),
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

pub(super) fn ref_badge(
    id: impl Into<SharedString>,
    label: &'static str,
    variant: GlBadgeVariant,
    cx: &App,
) -> AnyElement {
    GlBadge::new(id.into()).label(label).variant(variant).render(cx)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_selected_section(
    id_prefix: &'static str,
    current_ref: &str,
    cur_display: String,
    sel_def: bool,
    sel_prot: bool,
    p: RefPalette,
    pop: Entity<PopoverState>,
    on_copy: Option<OnCopyRef>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let copy_ref = current_ref.to_string();
    let sel_tip: SharedString = current_ref.to_string().into();
    let copy_btn = GlButton::new(SharedString::from(format!("{id_prefix}-copy")))
        .category(GlButtonCategory::Tertiary).size(GlButtonSize::Small)
        .icon("copy-to-clipboard").tooltip("Copy revision").aria_label("Copy revision")
        .on_click(move |_, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(copy_ref.clone()));
            if let Some(cb) = on_copy.as_ref() { cb(copy_ref.clone(), cx); }
        }).render_focusable(window, cx);
    let sel_def_badge = sel_def.then(|| ref_badge(format!("{id_prefix}-sel-def"), "default", GlBadgeVariant::Info, cx));
    let sel_prot_badge = sel_prot.then(|| ref_badge(format!("{id_prefix}-sel-prot"), "protected", GlBadgeVariant::Neutral, cx));
    div().w_full().flex().flex_col()
        .child(div().px_3().pt_1().pb_1p5().flex().items_center().justify_between()
            .child(div().text_size(TypeScale::S100.px()).font_weight(FontWeightToken::Bold.weight()).text_color(p.fg).child("Selected"))
            .child(copy_btn))
        .child(div().id(SharedString::from(format!("{id_prefix}-selected-row")))
            .mx_1p5().px_2p5().py_1p5().rounded(BorderRadius::Md.px()).bg(p.active_bg).cursor_pointer().flex().items_center().gap_2()
            .tooltip(move |w, cx| GlTooltip::new(sel_tip.clone()).build(w, cx))
            .on_click(move |_, window, cx| { pop.update(cx, |st, cx| st.dismiss(window, cx)); })
            .child(div().flex_shrink_0().child(GlIcon::new("check").size(GlIconSize::Px16).color(p.fg).build(cx)))
            .child(div().flex_1().min_w_0().text_size(TypeScale::S100.px()).text_color(p.fg).truncate().child(cur_display))
            .children(sel_def_badge)
            .children(sel_prot_badge)
            .test_support())
        .into_any_element()
}

pub(super) fn section_header(
    id_prefix: &'static str,
    title: &'static str,
    count: usize,
    p: RefPalette,
    cx: &App,
) -> impl IntoElement {
    div()
        .px_3().pb_1p5().flex().items_center().gap_1p5()
        .child(
            div()
                .text_size(TypeScale::S100.px())
                .font_weight(FontWeightToken::Bold.weight())
                .text_color(p.fg)
                .child(title),
        )
        .child(
            GlBadge::new(SharedString::from(format!("{id_prefix}-cnt-{title}")))
                .label(count.to_string())
                .variant(GlBadgeVariant::Neutral)
                .render(cx),
        )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_rows(
    id_prefix: &'static str,
    kind: &'static str,
    items: Vec<RefItem>,
    p: RefPalette,
    mono_font: SharedString,
    pop: Entity<PopoverState>,
    on_select: OnSelectRef,
    cx: &App,
) -> Vec<AnyElement> {
    items.into_iter().enumerate().map(|(ix, item)| {
        let (val, sel_cb, pop_item) = (item.value.clone(), on_select.clone(), pop.clone());
        let tip: SharedString = item.value.clone().into();
        let label_el = if item.mono {
            div().text_size(TypeScale::S100.px()).font_family(mono_font.clone()).text_color(p.fg).truncate().child(item.label)
        } else {
            div().text_size(TypeScale::S100.px()).text_color(p.fg).truncate().child(item.label)
        };
        let def_badge = item.is_default.then(|| {
            ref_badge(format!("{id_prefix}-{kind}-{ix}-def"), "default", GlBadgeVariant::Info, cx)
        });
        let prot_badge = item.is_protected.then(|| {
            ref_badge(format!("{id_prefix}-{kind}-{ix}-prot"), "protected", GlBadgeVariant::Neutral, cx)
        });
        div()
            .id(SharedString::from(format!("{id_prefix}-{kind}-{ix}")))
            .mx_1p5().px_2p5().py_1p5().rounded(BorderRadius::Md.px()).cursor_pointer()
            .hover(move |s| s.bg(p.hover_bg))
            .tooltip(move |w, cx| GlTooltip::new(tip.clone()).build(w, cx))
            .flex().items_center().gap_1p5()
            .on_click(move |_, window, cx| {
                pop_item.update(cx, |st, cx| st.dismiss(window, cx));
                sel_cb(val.clone(), window, cx);
            })
            .child(div().flex_1().min_w_0().child(label_el))
            .children(def_badge)
            .children(prot_badge)
            .test_support()
            .into_any_element()
    }).collect()
}
