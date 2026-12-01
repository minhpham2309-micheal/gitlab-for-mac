use gpui_kit::{
    base::StyledExt as _,
    component::{
        button::{Button, ButtonVariants as _},
        menu::{ContextMenuExt as _, DropdownMenu as _, PopupMenuItem},
        tooltip::Tooltip,
        ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _,
    },
    div, prelude::FluentBuilder as _, px, App, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window,
};

use crate::gitlab::GitLab;

use super::avatar::render_entity_avatar;
use super::pajamas_theme::{status_color, studio_panel_border, studio_shell_bg, tanuki_color};
use super::state::{AppState, TabId};

pub const TABBAR_HEIGHT: f32 = 34.0;

struct TabItemData {
    id: TabId,
    title: String,
    tooltip: String,
    avatar_url: Option<String>,
    is_blank: bool,
    has_live: bool,
    is_active: bool,
    screen_label: &'static str,
}

struct TabBarCtx<'a> {
    total_tabs: usize,
    has_closed: bool,
    client: Option<&'a GitLab>,
    state: &'a Entity<AppState>,
    focus: &'a FocusHandle,
}

fn run_tab_cmd(
    state: &Entity<AppState>,
    focus: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
    f: impl FnOnce(&mut AppState, &mut Context<AppState>),
) {
    window.close_all_dialogs(cx);
    state.update(cx, f);
    focus.focus(window, cx);
}

fn render_tab_item(
    item: &TabItemData,
    ix: usize,
    ctx: &TabBarCtx<'_>,
    cx: &mut App,
) -> impl IntoElement {
    let (total_tabs, has_closed, client, state, focus) =
        (ctx.total_tabs, ctx.has_closed, ctx.client, ctx.state, ctx.focus);
    let leading = if item.is_blank {
        Icon::new(IconName::Folder).size_3p5().text_color(cx.theme().muted_foreground).into_any_element()
    } else {
        render_entity_avatar(item.avatar_url.as_deref(), &item.title, px(16.), client, cx)
            .into_any_element()
    };

    let theme = cx.theme();
    let dark = theme.is_dark();
    let tab_id = item.id;
    let is_active = item.is_active;
    let disable_close = total_tabs == 1 && item.is_blank;
    let tip: SharedString = item.tooltip.clone().into();
    let panel_border = studio_panel_border(dark);
    let active_bg = theme.background;
    let fg = if is_active { theme.foreground } else { theme.muted_foreground };

    let (close_st, close_fh) = (state.clone(), focus.clone());
    let close_btn = div()
        .id(SharedString::from(format!("tab-close-{}", tab_id.0)))
        .flex_shrink_0().w(px(18.)).h(px(18.)).rounded_sm()
        .flex().items_center().justify_center().cursor_pointer()
        .text_color(if disable_close { theme.muted_foreground.opacity(0.35) } else { theme.muted_foreground })
        .when(!disable_close, |s| s.hover(|h| h.bg(theme.secondary_hover).text_color(theme.foreground)))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            if !disable_close {
                run_tab_cmd(&close_st, &close_fh, window, cx, |s, cx| s.close_tab(tab_id, cx));
            }
        })
        .child(Icon::new(IconName::Close).size_3())
        .test_support();

    let (click_st, mid_st, mid_fh) = (state.clone(), state.clone(), focus.clone());
    let (menu_st, menu_fh) = (state.clone(), focus.clone());

    div()
        .id(SharedString::from(format!("tab-item-{}", tab_id.0)))
        .relative().flex_shrink_0().min_w(px(96.)).max_w(px(180.)).h(px(28.))
        .px_2().gap_1p5().rounded_t_md().flex().items_center().cursor_pointer().text_color(fg)
        .when(is_active, |d| d.bg(active_bg).border_t_1().border_l_1().border_r_1().border_color(panel_border))
        .when(!is_active, |d| d.hover(|h| h.bg(theme.secondary_hover).text_color(theme.foreground)))
        .tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx))
        .on_click(move |_, _, cx| click_st.update(cx, |s, cx| s.activate_tab(tab_id, cx)))
        .on_mouse_down(MouseButton::Middle, move |_, window, cx| {
            cx.stop_propagation();
            run_tab_cmd(&mid_st, &mid_fh, window, cx, |s, cx| s.close_tab(tab_id, cx));
        })
        .children(is_active.then(|| {
            div().absolute().top_0().left_0().right_0().h(px(2.)).rounded_t_md().bg(tanuki_color())
        }))
        .child(div().flex_shrink_0().child(leading))
        .child(div().flex_1().min_w_0().text_xs().truncate().when(is_active, |d| d.font_semibold()).child(item.title.clone()))
        .children(item.has_live.then(|| {
            div().w(px(6.)).h(px(6.)).rounded_full().flex_shrink_0().bg(status_color("running", dark))
        }))
        .child(close_btn)
        .test_support()
        .context_menu(move |menu, _, _| {
            let (s1, f1) = (menu_st.clone(), menu_fh.clone());
            let (s2, f2) = (menu_st.clone(), menu_fh.clone());
            let (s3, f3) = (menu_st.clone(), menu_fh.clone());
            let (s4, f4) = (menu_st.clone(), menu_fh.clone());
            menu.item(PopupMenuItem::new("Close tab (⌘W)").disabled(disable_close).on_click(move |_, w, cx| {
                run_tab_cmd(&s1, &f1, w, cx, |s, cx| s.close_tab(tab_id, cx));
            }))
            .item(PopupMenuItem::new("Close other tabs").disabled(total_tabs <= 1).on_click(move |_, w, cx| {
                run_tab_cmd(&s2, &f2, w, cx, |s, cx| s.close_other_tabs(tab_id, cx));
            }))
            .item(PopupMenuItem::new("Close tabs to the right").disabled(ix + 1 >= total_tabs).on_click(move |_, w, cx| {
                run_tab_cmd(&s3, &f3, w, cx, |s, cx| s.close_tabs_to_right(tab_id, cx));
            }))
            .item(PopupMenuItem::separator())
            .item(PopupMenuItem::new("Reopen closed tab (⌘⇧T)").disabled(!has_closed).on_click(move |_, w, cx| {
                run_tab_cmd(&s4, &f4, w, cx, |s, cx| { s.reopen_closed_tab(cx); });
            }))
        })
}

pub fn render_tab_bar(
    state: &Entity<AppState>,
    tab_scroll: &ScrollHandle,
    focus: &FocusHandle,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let (items, client, has_closed) = {
        let st = state.read(cx);
        let active_id = st.active_tab_id;
        let items: Vec<TabItemData> = st.tabs.iter().map(|t| TabItemData {
            id: t.id,
            title: t.title(),
            tooltip: t.tooltip_text(),
            avatar_url: t.project.as_ref().and_then(|p| p.avatar_url.clone()),
            is_blank: t.is_blank_launcher(),
            has_live: t.counts.live_pipelines > 0 || t.busy,
            is_active: t.id == active_id,
            screen_label: t.screen.label(),
        }).collect();
        (items, st.gitlab.clone(), !st.closed_tabs.is_empty())
    };

    let total = items.len();
    let dark = cx.theme().is_dark();
    let (hover_bg, muted_fg, fg) = (cx.theme().secondary_hover, cx.theme().muted_foreground, cx.theme().foreground);
    let mut strip = div()
        .id("tabbar-scroll")
        .flex_1().min_w_0().h_full().overflow_x_scroll().track_scroll(tab_scroll)
        .flex().items_end().gap_1();

    let ctx = TabBarCtx { total_tabs: total, has_closed, client: client.as_ref(), state, focus };
    for (ix, item) in items.iter().enumerate() {
        strip = strip.child(render_tab_item(item, ix, &ctx, cx));
    }

    let (new_st, new_fh) = (state.clone(), focus.clone());
    let new_btn = div()
        .id("tabbar-new-tab")
        .w(px(24.)).h(px(24.)).rounded_md().flex().items_center().justify_center()
        .cursor_pointer().text_color(muted_fg)
        .hover(move |h| h.bg(hover_bg).text_color(fg))
        .tooltip(|w, cx| Tooltip::new("New tab (⌘T)").build(w, cx))
        .on_click(move |_, window, cx| {
            run_tab_cmd(&new_st, &new_fh, window, cx, |s, cx| { s.open_new_tab(cx); });
        })
        .child(Icon::new(IconName::Plus).size_3p5())
        .test_support();

    let all_tabs_btn = (total > 1).then(|| {
        let menu_items: Vec<(TabId, String, bool)> = items
            .iter()
            .map(|i| (i.id, format!("{} · {}", i.title, i.screen_label), i.is_active))
            .collect();
        let st_menu = state.clone();
        Button::new("tabbar-all-tabs")
            .ghost().xsmall().label(format!("{total}")).icon(Icon::new(IconName::ChevronDown).size_3())
            .dropdown_menu(move |mut menu, _, _| {
                for (id, label, active) in &menu_items {
                    let (tab_id, ent) = (*id, st_menu.clone());
                    menu = menu.item(
                        PopupMenuItem::new(label.clone()).checked(*active)
                            .on_click(move |_, _, cx| ent.update(cx, |s, cx| s.activate_tab(tab_id, cx))),
                    );
                }
                menu
            })
    });

    div()
        .id("glab-tabbar")
        .w_full().h(px(TABBAR_HEIGHT)).flex_shrink_0().px_2()
        .bg(studio_shell_bg(dark)).border_b_1().border_color(studio_panel_border(dark))
        .flex().items_center().gap_1()
        .child(strip)
        .child(div().flex_shrink_0().flex().items_center().gap_1().child(new_btn).children(all_tabs_btn))
        .test_support()
}
