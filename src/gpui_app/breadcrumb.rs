//! Unified Studio panel breadcrumb styled with compiled Pajamas tokens & icons.

use gpui_kit::{
    base::StyledExt as _,
    div, px, AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, TestSupportExt as _,
};

use crate::nav::Screen;

use super::pajamas::{
    components::{GlButton, GlButtonCategory, GlButtonSize},
    foundations::{GlIcon, GlIconSize, SpacingScale, TypeScale},
    tokens::ActivePajamasTokens as _,
};
use super::safe_url::safe_open_url;
use super::state::{AppState, LabelFormBreadcrumb, ScreenCommand};

pub const PANEL_BREADCRUMB_H: f32 = 40.0;

fn is_global_screen(screen: Screen) -> bool {
    matches!(screen, Screen::Projects | Screen::Todos | Screen::Console | Screen::Preferences)
}

fn sep(cx: &App) -> AnyElement {
    GlIcon::new("chevron-right")
        .size(GlIconSize::Px12)
        .color(cx.pajamas().icon_subtle.hsla())
        .build(cx)
        .into_any_element()
}

fn crumb_link(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    cx: &App,
    on_click: impl Fn(&mut App) + 'static,
) -> AnyElement {
    let t = cx.pajamas();
    div()
        .id(id.into())
        .cursor_pointer()
        .text_color(t.text_subtle.hsla())
        .hover(move |s| s.text_color(t.text_default.hsla()))
        .on_click(move |_, _, cx| on_click(cx))
        .child(label.into())
        .test_support()
        .into_any_element()
}

fn crumb_current(id: Option<&'static str>, label: impl Into<SharedString>, cx: &App) -> AnyElement {
    let fg = cx.pajamas().text_heading.hsla();
    if let Some(el_id) = id {
        div().id(el_id).font_semibold().text_color(fg).child(label.into()).test_support().into_any_element()
    } else {
        div().font_semibold().text_color(fg).child(label.into()).into_any_element()
    }
}

pub fn render_panel_breadcrumb(state: &Entity<AppState>, cx: &App) -> Option<impl IntoElement + use<>> {
    let st = state.read(cx);
    let tab = st.active_tab();
    let screen = tab.screen;
    if screen == Screen::MergeRequests {
        return None;
    }

    let t = cx.pajamas();
    let project = tab.project.clone();
    let active_group_path = tab.active_group_path.clone();
    let web_url = tab
        .summary
        .active_web_url
        .clone()
        .or_else(|| project.as_ref().map(|p| p.web_url.clone()));

    let mut trail = div()
        .flex()
        .items_center()
        .flex_wrap()
        .gap(px(SpacingScale::S2))
        .min_w_0()
        .text_size(TypeScale::S100.px());

    if screen == Screen::Groups {
        if let Some(full_path) = active_group_path.as_deref().filter(|p| !p.is_empty()) {
            let st_root = state.clone();
            trail = trail.child(crumb_link("bc-groups-root", "Groups", cx, move |cx| {
                st_root.update(cx, |s, cx| s.open_group(None, cx));
            }));
            let segs: Vec<&str> = full_path.split('/').filter(|s| !s.is_empty()).collect();
            let last_ix = segs.len().saturating_sub(1);
            let mut acc = String::new();
            for (ix, seg) in segs.into_iter().enumerate() {
                if !acc.is_empty() { acc.push('/'); }
                acc.push_str(seg);
                trail = trail.child(sep(cx));
                if ix == last_ix {
                    trail = trail.child(crumb_current(None, seg.to_string(), cx));
                } else {
                    let (target, st_seg) = (acc.clone(), state.clone());
                    trail = trail.child(crumb_link(format!("bc-group-seg-{ix}"), seg.to_string(), cx, move |cx| {
                        st_seg.update(cx, |s, cx| s.open_group(Some(target.clone()), cx));
                    }));
                }
            }
        } else {
            let st_work = state.clone();
            trail = trail
                .child(crumb_link("bc-your-work", "Your work", cx, move |cx| {
                    st_work.update(cx, |s, cx| s.set_screen(Screen::Projects, cx));
                }))
                .child(sep(cx))
                .child(crumb_current(None, "Groups", cx));
        }
    } else if is_global_screen(screen) || project.is_none() {
        let st_work = state.clone();
        trail = trail
            .child(crumb_link("bc-your-work", "Your work", cx, move |cx| {
                st_work.update(cx, |s, cx| s.set_screen(Screen::Projects, cx));
            }))
            .child(sep(cx))
            .child(crumb_current(None, screen.label(), cx));
    } else if let Some(project) = project {
        let segments: Vec<String> = project.path_with_namespace.split('/').map(str::to_owned).collect();
        let last_ix = segments.len().saturating_sub(1);
        let mut acc = String::new();
        for (ix, seg) in segments.into_iter().enumerate() {
            if ix > 0 { trail = trail.child(sep(cx)); acc.push('/'); }
            acc.push_str(&seg);
            let is_project = ix == last_ix;
            let label = if is_project { project.name.clone() } else { seg };
            if is_project && screen == Screen::ProjectOverview {
                trail = trail.child(crumb_current(None, label, cx));
            } else {
                let (st_seg, group_path) = (state.clone(), acc.clone());
                trail = trail.child(crumb_link(format!("ns-seg-{ix}"), label, cx, move |cx| {
                    if is_project {
                        st_seg.update(cx, |s, cx| s.set_screen(Screen::ProjectOverview, cx));
                    } else {
                        st_seg.update(cx, |s, cx| s.open_group(Some(group_path.clone()), cx));
                    }
                }));
            }
        }
        if screen == Screen::Tags && tab.summary.creating_tag {
            let st_tags = state.clone();
            trail = trail
                .child(sep(cx))
                .child(crumb_link("bc-tags-list", "Tags", cx, move |cx| {
                    st_tags.update(cx, |s, cx| s.dispatch_command(ScreenCommand::ShowTagsList, cx));
                }))
                .child(sep(cx))
                .child(crumb_current(Some("bc-tags-new"), "New tag", cx));
        } else if screen == Screen::Labels
            && let Some(mode) = tab.summary.label_form_mode.clone()
        {
            let st_labels = state.clone();
            let leaf = match mode {
                LabelFormBreadcrumb::New => "New label".to_string(),
                LabelFormBreadcrumb::Edit(title) => format!("Edit {title}"),
            };
            trail = trail
                .child(sep(cx))
                .child(crumb_link("bc-labels-list", "Labels", cx, move |cx| {
                    st_labels.update(cx, |s, cx| s.dispatch_command(ScreenCommand::ShowLabelsList, cx));
                }))
                .child(sep(cx))
                .child(crumb_current(Some("bc-labels-form"), leaf, cx));
        } else if screen != Screen::ProjectOverview {
            trail = trail.child(sep(cx)).child(crumb_current(None, screen.label(), cx));
        }
    }

    let open_web = web_url.map(|url| {
        GlButton::new("panel-open-web")
            .icon("external-link")
            .category(GlButtonCategory::Tertiary)
            .size(GlButtonSize::Small)
            .on_click(move |_, _, _| { let _ = safe_open_url(&url); })
            .render(cx)
    });

    Some(
        div()
            .id("studio-panel-breadcrumb")
            .w_full()
            .h(px(PANEL_BREADCRUMB_H))
            .flex_shrink_0()
            .px_6()
            .border_b_1()
            .border_color(t.border_subtle.hsla())
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(trail)
            .children(open_web)
            .test_support(),
    )
}
