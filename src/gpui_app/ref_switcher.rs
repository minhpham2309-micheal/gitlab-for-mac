use std::sync::Arc;

use gpui_kit::{
    base::StyledExt as _,
    component::{
        button::{Button, ButtonVariants as _},
        input::{Input, InputState},
        popover::{Popover, PopoverState},
        scroll::{Scrollbar, ScrollbarMode},
        ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _,
    },
    div, point, px, Anchor, AnyElement, App, AppContext as _, ClipboardItem, Entity,
    Focusable as _, InteractiveElement as _, IntoElement, ParentElement as _, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
};

use crate::gitlab::{Branch, RepoTag};
use crate::text_util::ellipsis;

use super::ref_switcher_rows::{build_rows, display_ref_label, ref_badge, section_header, RefItem, RefPalette};

pub struct RefSwitcherState {
    pub search_input: Entity<InputState>,
    pub scroll_handle: ScrollHandle,
}

impl RefSwitcherState {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder("Search by Git revision"));
        Self { search_input, scroll_handle: ScrollHandle::new() }
    }

    pub fn reset(&self, window: &mut Window, cx: &mut App) {
        self.search_input.update(cx, |inp, cx| inp.set_value("", window, cx));
        self.scroll_handle.set_offset(point(px(0.), px(0.)));
    }
}

pub type OnSelectRef = Arc<dyn Fn(String, &mut Window, &mut App) + 'static>;
pub type OnCopyRef = Arc<dyn Fn(String, &mut App) + 'static>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefCommitChoice {
    pub sha: String,
    pub short_id: String,
}

#[derive(Clone, Copy, Debug)]
pub struct RefSwitcherLayout {
    pub trigger_width: Option<f32>,
    pub popover_width: f32,
    pub show_branch_icon: bool,
    pub disabled: bool,
}

impl RefSwitcherLayout {
    pub const fn compact() -> Self {
        Self { trigger_width: None, popover_width: 380.0, show_branch_icon: true, disabled: false }
    }

    pub const fn form_field(disabled: bool) -> Self {
        Self { trigger_width: Some(280.0), popover_width: 280.0, show_branch_icon: false, disabled }
    }
}

impl Default for RefSwitcherLayout {
    fn default() -> Self { Self::compact() }
}

pub struct RefSwitcherProps<'a> {
    pub id_prefix: &'static str,
    pub trigger_id: &'static str,
    pub current_ref: &'a str,
    pub default_branch: Option<&'a str>,
    pub branches: &'a [Branch],
    pub tags: &'a [RepoTag],
    pub commits: &'a [RefCommitChoice],
    pub searching_commits: bool,
    pub layout: RefSwitcherLayout,
    pub state: &'a RefSwitcherState,
    pub on_select: OnSelectRef,
    pub on_copy: Option<OnCopyRef>,
}

pub fn render_ref_switcher(props: RefSwitcherProps<'_>, cx: &App) -> impl IntoElement + use<> {
    let mono = cx.theme().mono_font_family.clone();
    let muted = cx.theme().muted_foreground;
    let display_cur = display_ref_label(props.current_ref);
    let trigger = if let Some(width) = props.layout.trigger_width {
        Button::new(props.trigger_id)
            .outline().small().w(px(width)).disabled(props.layout.disabled)
            .child(
                div().flex_1().w_full().min_w_0().flex().items_center().justify_between().gap_2()
                    .child(div().flex_1().min_w_0().font_family(mono.clone()).truncate().child(display_cur.clone()))
                    .child(Icon::new(IconName::ChevronDown).size_3p5().text_color(muted).flex_shrink_0()),
            )
    } else {
        let mut btn = Button::new(props.trigger_id)
            .outline().small().disabled(props.layout.disabled).font_family(mono.clone())
            .label(format!("{} ▾", ellipsis(&display_cur, 22)));
        if props.layout.show_branch_icon {
            btn = btn.icon(Icon::empty().path("icons/glab-branch.svg").size_3p5());
        }
        btn
    };

    let (id_prefix, current_ref) = (props.id_prefix, props.current_ref.to_string());
    let default_branch = props.default_branch.filter(|s| !s.is_empty()).map(str::to_string);
    let mut branches: Vec<RefItem> = props.branches.iter().map(|b| RefItem {
        label: b.name.clone(), value: b.name.clone(),
        is_default: b.default || default_branch.as_deref() == Some(b.name.as_str()),
        is_protected: b.protected, mono: false,
    }).collect();
    if let Some(def) = default_branch.as_ref()
        && !branches.iter().any(|b| b.value == *def)
    {
        branches.insert(0, RefItem {
            label: def.clone(), value: def.clone(),
            is_default: true, is_protected: false, mono: false,
        });
    }
    branches.sort_by_key(|b| !b.is_default);
    let tags: Vec<RefItem> = props.tags.iter()
        .map(|t| RefItem { label: t.name.clone(), value: t.name.clone(), is_default: false, is_protected: t.protected, mono: false })
        .collect();
    let commits: Vec<RefItem> = props.commits.iter()
        .map(|c| RefItem { label: c.short_id.clone(), value: c.sha.clone(), is_default: false, is_protected: false, mono: true })
        .collect();
    let searching_commits = props.searching_commits;
    let pop_w = props.layout.popover_width;
    let (search_input, scroll_handle) = (props.state.search_input.clone(), props.state.scroll_handle.clone());
    let (search_focus, on_select, on_copy) = (search_input.focus_handle(cx), props.on_select, props.on_copy);
    let (reset_input, reset_scroll) = (search_input.clone(), scroll_handle.clone());

    Popover::new(SharedString::from(format!("{id_prefix}-popover")))
        .anchor(Anchor::TopLeft).arrow(true).p_0().w(px(pop_w)).track_focus(&search_focus).trigger(trigger)
        .on_open_change(move |open, window, cx| {
            if !*open {
                reset_input.update(cx, |inp, cx| inp.set_value("", window, cx));
                reset_scroll.set_offset(point(px(0.), px(0.)));
            }
        })
        .content(move |_: &mut PopoverState, _window, cx| {
            let pop = cx.entity();
            let raw_q = search_input.read(cx).value().trim().to_string();
            let q = raw_q.to_ascii_lowercase();
            let p = RefPalette::from_app(cx);
            let mono_font = cx.theme().mono_font_family.clone();
            let cur_display = display_ref_label(&current_ref);
            let show_sel = !current_ref.is_empty()
                && (q.is_empty() || current_ref.to_ascii_lowercase().contains(&q) || cur_display.to_ascii_lowercase().contains(&q));
            let sel_def = branches.iter().find(|b| b.value == current_ref).map(|b| b.is_default)
                .unwrap_or_else(|| default_branch.as_deref() == Some(current_ref.as_str()));
            let sel_prot = branches.iter().find(|b| b.value == current_ref).map(|b| b.is_protected)
                .or_else(|| tags.iter().find(|t| t.value == current_ref).map(|t| t.is_protected)).unwrap_or(false);

            let filt_b: Vec<RefItem> = branches.iter().filter(|b| !(show_sel && b.value == current_ref) && (q.is_empty() || b.label.to_ascii_lowercase().contains(&q))).cloned().collect();
            let filt_t: Vec<RefItem> = tags.iter().filter(|t| !(show_sel && t.value == current_ref) && (q.is_empty() || t.label.to_ascii_lowercase().contains(&q))).cloned().collect();
            let filt_c: Vec<RefItem> = commits.iter().filter(|c| !(show_sel && c.value == current_ref)).cloned().collect();

            let mut sections: Vec<AnyElement> = Vec::new();
            if show_sel {
                let (copy_ref, copy_cb, pop_sel) = (current_ref.clone(), on_copy.clone(), pop.clone());
                sections.push(
                    div().w_full().flex().flex_col()
                        .child(div().px_3().pt_1().pb_1p5().flex().items_center().justify_between()
                            .child(div().text_xs().font_semibold().text_color(p.fg).child("Selected"))
                            .child(Button::new(SharedString::from(format!("{id_prefix}-copy"))).ghost().xsmall().icon(Icon::new(IconName::Copy).size_3p5())
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(copy_ref.clone()));
                                    if let Some(cb) = copy_cb.as_ref() { cb(copy_ref.clone(), cx); }
                                })))
                        .child(div().id(SharedString::from(format!("{id_prefix}-selected-row")))
                            .mx_1p5().px_2p5().py_1p5().rounded_md().bg(p.active_bg).cursor_pointer().flex().items_center().gap_2()
                            .on_click(move |_, window, cx| { pop_sel.update(cx, |st, cx| st.dismiss(window, cx)); })
                            .child(Icon::new(IconName::Check).size_3p5().text_color(p.fg).flex_shrink_0())
                            .child(div().text_xs().text_color(p.fg).truncate().child(cur_display))
                            .children(sel_def.then(|| ref_badge("default", p.def_bg, p.def_fg)))
                            .children(sel_prot.then(|| ref_badge("protected", p.prot_bg, p.prot_fg)))
                            .test_support())
                        .into_any_element(),
                );
            }
            for (title, kind, list) in [("Branches", "branch", filt_b), ("Tags", "tag", filt_t), ("Commits", "commit", filt_c)] {
                if list.is_empty() { continue; }
                let mut wrap = div().w_full().flex().flex_col();
                if !sections.is_empty() { wrap = wrap.mt_2().pt_2().border_t_1().border_color(p.border); }
                sections.push(wrap.child(section_header(title, list.len(), p)).children(build_rows(id_prefix, kind, list, p, mono_font.clone(), pop.clone(), on_select.clone())).into_any_element());
            }
            if sections.is_empty() {
                let empty_msg = if searching_commits {
                    "Searching…".to_string()
                } else if !raw_q.is_empty() {
                    format!("No matching results for \"{raw_q}\"")
                } else {
                    "No matching Git revisions".to_string()
                };
                sections.push(div().px_3().py_6().flex().items_center().justify_center().text_xs().text_color(p.muted).child(empty_msg).into_any_element());
            }

            let list_scroll = div().id(SharedString::from(format!("{id_prefix}-scroll")))
                .w_full().max_h(px(280.)).overflow_y_scroll().track_scroll(&scroll_handle)
                .pr_3().py_1p5().flex().flex_col().children(sections).test_support();

            div().id(SharedString::from(format!("{id_prefix}-panel"))).w_full().flex().flex_col()
                .child(div().px_3p5().py_2p5().border_b_1().border_color(p.border).text_sm().font_semibold().text_color(p.fg).child("Select Git revision"))
                .child(div().px_2p5().py_2().border_b_1().border_color(p.border).child(
                    div().h(px(32.)).px_2().rounded_md().bg(p.bg).border_1().border_color(p.input_b).flex().items_center().gap_1p5()
                        .child(Icon::new(IconName::Search).size_3p5().text_color(p.muted))
                        .child(div().flex_1().min_w_0().child(Input::new(&search_input).appearance(false).cleanable(true).small())),
                ))
                .child(div().relative().w_full().child(list_scroll).child(
                    div().absolute().inset_0().child(
                        Scrollbar::vertical(&scroll_handle)
                            .id(SharedString::from(format!("{id_prefix}-scrollbar")))
                            .mode(ScrollbarMode::Always)
                            .viewport_from_layout(),
                    ),
                ))
                .test_support()
        })
}
