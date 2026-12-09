//! Unified Studio panel breadcrumb delegated to Pajamas [`GlBreadcrumb`].

use gpui_kit::{
    div, px, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    Styled as _, TestSupportExt as _, Window,
};

use crate::nav::Screen;

use super::pajamas::{
    components::{GlBreadcrumb, GlBreadcrumbItem, GlBreadcrumbSize, GlButton, GlButtonCategory, GlButtonSize},
    tokens::ActivePajamasTokens as _,
};
use super::safe_url::safe_open_url;
use super::state::{AppState, LabelFormBreadcrumb, ScreenCommand};

pub const PANEL_BREADCRUMB_H: f32 = 40.0;

fn is_global_screen(screen: Screen) -> bool {
    matches!(screen, Screen::Projects | Screen::Todos | Screen::Console | Screen::Preferences)
}

#[derive(Clone)]
enum CrumbAction {
    OpenProjects,
    OpenGroup(Option<String>),
    OpenOverview,
    ShowTagsList,
    ShowLabelsList,
    Current,
}

fn push_crumb(
    items: &mut Vec<GlBreadcrumbItem>,
    actions: &mut Vec<(SharedString, CrumbAction)>,
    item: GlBreadcrumbItem,
    action: CrumbAction,
) {
    actions.push((item.id.clone(), action));
    items.push(item);
}

pub fn render_panel_breadcrumb(
    state: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> Option<impl IntoElement + use<>> {
    let st = state.read(cx);
    let tab = st.active_tab();
    let screen = tab.screen;
    if screen == Screen::MergeRequests {
        return None;
    }

    let project = tab.project.clone();
    let active_group_path = tab.active_group_path.clone();
    let web_url = tab
        .summary
        .active_web_url
        .clone()
        .or_else(|| project.as_ref().map(|p| p.web_url.clone()));
    let creating_tag = tab.summary.creating_tag;
    let label_form_mode = tab.summary.label_form_mode.clone();

    let mut items = Vec::new();
    let mut actions = Vec::new();

    if screen == Screen::Groups {
        if let Some(full_path) = active_group_path.as_deref().filter(|p| !p.is_empty()) {
            push_crumb(&mut items, &mut actions, GlBreadcrumbItem::new("bc-groups-root", "Groups"), CrumbAction::OpenGroup(None));
            let segs: Vec<&str> = full_path.split('/').filter(|s| !s.is_empty()).collect();
            let last_ix = segs.len().saturating_sub(1);
            let mut acc = String::new();
            for (ix, seg) in segs.into_iter().enumerate() {
                if !acc.is_empty() { acc.push('/'); }
                acc.push_str(seg);
                let act = if ix == last_ix { CrumbAction::Current } else { CrumbAction::OpenGroup(Some(acc.clone())) };
                push_crumb(&mut items, &mut actions, GlBreadcrumbItem::new(format!("bc-group-seg-{ix}"), seg.to_string()), act);
            }
        } else {
            push_crumb(&mut items, &mut actions, GlBreadcrumbItem::new("bc-your-work", "Your work"), CrumbAction::OpenProjects);
            push_crumb(&mut items, &mut actions, GlBreadcrumbItem::new("bc-groups-current", "Groups"), CrumbAction::Current);
        }
    } else if is_global_screen(screen) || project.is_none() {
        push_crumb(&mut items, &mut actions, GlBreadcrumbItem::new("bc-your-work", "Your work"), CrumbAction::OpenProjects);
        push_crumb(&mut items, &mut actions, GlBreadcrumbItem::new("bc-current", screen.label()), CrumbAction::Current);
    } else if let Some(project) = project {
        let segments: Vec<String> = project.path_with_namespace.split('/').map(str::to_owned).collect();
        let last_ix = segments.len().saturating_sub(1);
        let mut acc = String::new();
        for (ix, seg) in segments.into_iter().enumerate() {
            if ix > 0 { acc.push('/'); }
            acc.push_str(&seg);
            let is_project = ix == last_ix;
            let mut item = GlBreadcrumbItem::new(
                format!("ns-seg-{ix}"),
                if is_project { project.name.clone() } else { seg },
            );
            if is_project {
                item = item.avatar_label(project.name.clone());
            }
            let act = if is_project && screen == Screen::ProjectOverview {
                CrumbAction::Current
            } else if is_project {
                CrumbAction::OpenOverview
            } else {
                CrumbAction::OpenGroup(Some(acc.clone()))
            };
            push_crumb(&mut items, &mut actions, item, act);
        }
        if screen == Screen::Tags && creating_tag {
            push_crumb(&mut items, &mut actions, GlBreadcrumbItem::new("bc-tags-list", "Tags"), CrumbAction::ShowTagsList);
            push_crumb(&mut items, &mut actions, GlBreadcrumbItem::new("bc-tags-new", "New tag"), CrumbAction::Current);
        } else if screen == Screen::Labels
            && let Some(mode) = label_form_mode
        {
            let leaf = match mode {
                LabelFormBreadcrumb::New => "New label".to_string(),
                LabelFormBreadcrumb::Edit(title) => format!("Edit {title}"),
            };
            push_crumb(&mut items, &mut actions, GlBreadcrumbItem::new("bc-labels-list", "Labels"), CrumbAction::ShowLabelsList);
            push_crumb(&mut items, &mut actions, GlBreadcrumbItem::new("bc-labels-form", leaf), CrumbAction::Current);
        } else if screen != Screen::ProjectOverview {
            push_crumb(&mut items, &mut actions, GlBreadcrumbItem::new("bc-screen-current", screen.label()), CrumbAction::Current);
        }
    }

    let st_sel = state.clone();
    let trail = GlBreadcrumb::new("studio-panel-gl-breadcrumb", items)
        .size(GlBreadcrumbSize::Sm)
        .max_visible(4)
        .preserve_item_ids(true)
        .on_select(move |item, _, _, cx| {
            let Some((_, act)) = actions.iter().find(|(id, _)| *id == item.id) else { return; };
            match act {
                CrumbAction::OpenProjects => st_sel.update(cx, |s, cx| s.set_screen(Screen::Projects, cx)),
                CrumbAction::OpenGroup(path) => {
                    let target = path.clone();
                    st_sel.update(cx, |s, cx| s.open_group(target, cx));
                }
                CrumbAction::OpenOverview => st_sel.update(cx, |s, cx| s.set_screen(Screen::ProjectOverview, cx)),
                CrumbAction::ShowTagsList => st_sel.update(cx, |s, cx| s.dispatch_command(ScreenCommand::ShowTagsList, cx)),
                CrumbAction::ShowLabelsList => st_sel.update(cx, |s, cx| s.dispatch_command(ScreenCommand::ShowLabelsList, cx)),
                CrumbAction::Current => st_sel.update(cx, |s, cx| s.dispatch_command(ScreenCommand::Refresh, cx)),
            }
        })
        .render(window, cx);

    let open_web = web_url.map(|url| {
        GlButton::new("panel-open-web")
            .icon("external-link")
            .category(GlButtonCategory::Tertiary)
            .size(GlButtonSize::Small)
            .tooltip("Open in GitLab Web")
            .aria_label("Open in GitLab Web")
            .on_click(move |_, _, _| { let _ = safe_open_url(&url); })
            .render_focusable(window, cx)
    });

    let border = cx.pajamas().border_subtle.hsla();
    Some(
        div()
            .id("studio-panel-breadcrumb")
            .w_full()
            .h(px(PANEL_BREADCRUMB_H))
            .flex_shrink_0()
            .px_4()
            .border_b_1()
            .border_color(border)
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .child(div().flex_1().min_w_0().overflow_hidden().child(trail))
            .children(open_web)
            .test_support(),
    )
}
