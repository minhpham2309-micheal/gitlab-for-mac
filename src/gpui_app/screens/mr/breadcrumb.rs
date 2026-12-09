use gpui_kit::{
    div, px, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, TestSupportExt as _, Window,
};

use crate::gitlab::Project;
use crate::nav::Screen;

use super::super::super::breadcrumb::PANEL_BREADCRUMB_H;
use super::super::super::pajamas::{
    components::{GlBreadcrumb, GlBreadcrumbItem, GlBreadcrumbSize, GlButton, GlButtonCategory, GlButtonSize},
    tokens::ActivePajamasTokens as _,
};
use super::super::super::safe_url::safe_open_url;
use super::super::super::state::{AppState, ScreenCommand};
use super::MergeRequestsView;

#[derive(Clone)]
enum MrCrumbAction {
    OpenGroup(String),
    OpenOverview,
    BackToList,
    Current,
}

pub fn render_mr_breadcrumb(
    project: &Project,
    active_mr_iid: Option<u64>,
    app_state: &Entity<AppState>,
    window: &mut Window,
    cx: &mut Context<MergeRequestsView>,
) -> impl IntoElement + use<> {
    let segments: Vec<&str> = project.path_with_namespace.split('/').collect();
    let last_ix = segments.len().saturating_sub(1);
    let web_url = match active_mr_iid {
        Some(iid) => format!("{}/-/merge_requests/{iid}", project.web_url.trim_end_matches('/')),
        None => format!("{}/-/merge_requests", project.web_url.trim_end_matches('/')),
    };

    let mut items = Vec::new();
    let mut actions: Vec<(SharedString, MrCrumbAction)> = Vec::new();
    let mut acc = String::new();
    for (ix, seg) in segments.into_iter().enumerate() {
        if ix > 0 { acc.push('/'); }
        acc.push_str(seg);
        let is_project = ix == last_ix;
        let id: SharedString = format!("mr-bc-seg-{ix}").into();
        let mut item = GlBreadcrumbItem::new(id.clone(), if is_project { project.name.clone() } else { seg.to_string() });
        if is_project {
            item = item.avatar_label(project.name.clone());
        }
        let act = if is_project { MrCrumbAction::OpenOverview } else { MrCrumbAction::OpenGroup(acc.clone()) };
        actions.push((id, act));
        items.push(item);
    }

    if let Some(iid) = active_mr_iid {
        actions.push(("mr-bc-list".into(), MrCrumbAction::BackToList));
        items.push(GlBreadcrumbItem::new("mr-bc-list", "Merge requests"));
        actions.push(("mr-bc-iid".into(), MrCrumbAction::Current));
        items.push(GlBreadcrumbItem::new("mr-bc-iid", format!("!{iid}")));
    } else {
        actions.push(("mr-bc-list-active".into(), MrCrumbAction::Current));
        items.push(GlBreadcrumbItem::new("mr-bc-list-active", "Merge requests"));
    }

    let st_sel = app_state.clone();
    let view_weak = cx.entity().downgrade();
    let trail = GlBreadcrumb::new("mr-gl-breadcrumb", items)
        .size(GlBreadcrumbSize::Sm)
        .max_visible(5)
        .preserve_item_ids(true)
        .on_select(move |item, _, _, cx| {
            let Some((_, act)) = actions.iter().find(|(id, _)| *id == item.id) else { return; };
            match act {
                MrCrumbAction::OpenGroup(path) => {
                    let target = path.clone();
                    st_sel.update(cx, |s, cx| s.open_group(Some(target), cx));
                }
                MrCrumbAction::OpenOverview => st_sel.update(cx, |s, cx| s.set_screen(Screen::ProjectOverview, cx)),
                MrCrumbAction::BackToList => {
                    let _ = view_weak.update(cx, |this, cx| this.back_to_list(cx));
                }
                MrCrumbAction::Current => st_sel.update(cx, |s, cx| s.dispatch_command(ScreenCommand::Refresh, cx)),
            }
        })
        .render(window, cx);

    let open_web = GlButton::new("mr-bc-open-web")
        .icon("external-link")
        .category(GlButtonCategory::Tertiary)
        .size(GlButtonSize::Small)
        .tooltip("Open in GitLab Web")
        .aria_label("Open in GitLab Web")
        .on_click(move |_, _, _| { let _ = safe_open_url(&web_url); })
        .render_focusable(window, cx);

    let border = cx.pajamas().border_subtle.hsla();
    div()
        .id("mr-breadcrumb-bar")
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
        .child(open_web)
        .test_support()
}
