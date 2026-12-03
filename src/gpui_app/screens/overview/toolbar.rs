use std::sync::Arc;

use gpui_kit::{
    component::{
        button::{Button, ButtonVariants as _},
        menu::{DropdownMenu as _, PopupMenuItem},
        ActiveTheme as _, Icon, IconName, Sizable as _,
    },
    div, ClipboardItem, Context, IntoElement, ParentElement as _, SharedString, Styled as _,
};

use crate::gitlab::{Project, ProjectDetail};

use super::super::super::ref_switcher::{render_ref_switcher, RefSwitcherLayout, RefSwitcherProps};
use super::super::super::safe_url::safe_open_url;
use super::super::super::state::ScreenCommand;
use super::ProjectOverviewView;

pub fn render_repo_toolbar(
    view: &ProjectOverviewView,
    project: &Project,
    detail: Option<&ProjectDetail>,
    cx: &mut Context<ProjectOverviewView>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let view_weak = cx.entity().downgrade();
    let state_copy_ref = view.state.clone();
    let default_branch = detail
        .and_then(|d| d.default_branch.as_deref())
        .or(project.default_branch.as_deref());

    let ref_dropdown = render_ref_switcher(
        RefSwitcherProps {
            id_prefix: "ov-ref",
            trigger_id: "ov-ref-select",
            current_ref: &view.current_ref,
            default_branch,
            branches: &view.branches,
            tags: &view.tags,
            commits: &[],
            searching_commits: false,
            layout: RefSwitcherLayout::compact(),
            state: &view.ref_switcher,
            on_select: Arc::new(move |name, _, cx| {
                let _ = view_weak.update(cx, |this, cx| this.select_ref(name, cx));
            }),
            on_copy: Some(Arc::new(move |name, cx| {
                state_copy_ref.update(cx, |s, cx| s.set_status(format!("Copied ref {name}"), cx));
            })),
        },
        cx,
    );

    let repo_slug = detail
        .map(|d| d.path.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| project.path_with_namespace.rsplit('/').next().unwrap_or(&project.name))
        .to_string();

    let mut path_crumb = div()
        .flex()
        .items_center()
        .gap_1()
        .min_w_0()
        .overflow_hidden()
        .child(
            Button::new("ov-path-root")
                .ghost()
                .xsmall()
                .label(repo_slug)
                .on_click(cx.listener(|this, _, _, cx| this.navigate_dir(String::new(), cx))),
        );

    if !view.current_path.is_empty() {
        let mut acc = String::new();
        for (ix, seg) in view.current_path.split('/').enumerate() {
            if !acc.is_empty() { acc.push('/'); }
            acc.push_str(seg);
            let target = acc.clone();
            path_crumb = path_crumb
                .child(div().text_xs().text_color(theme.muted_foreground).child("/"))
                .child(
                    Button::new(SharedString::from(format!("ov-path-{ix}")))
                        .ghost()
                        .xsmall()
                        .label(seg.to_string())
                        .on_click(cx.listener(move |this, _, _, cx| this.navigate_dir(target.clone(), cx))),
                );
        }
    }

    let web_base = project.web_url.trim_end_matches('/').to_string();
    let ref_enc = urlencoding::encode(&view.current_ref).into_owned();
    let ssh_url = detail.and_then(|d| d.ssh_url_to_repo.clone());
    let http_url = detail
        .and_then(|d| d.http_url_to_repo.clone())
        .or_else(|| Some(format!("{web_base}.git")));
    let zip_url = format!("{web_base}/-/archive/{ref_enc}/archive.zip");
    let tar_url = format!("{web_base}/-/archive/{ref_enc}/archive.tar.gz");
    let state_copy = view.state.clone();
    let state_new_tag = view.state.clone();
    let cur_ref_for_tag = view.current_ref.clone();
    let web_new = web_base.clone();
    let ref_new = ref_enc.clone();

    let can_push = view
        .state
        .read(cx)
        .tab(view.tab_id)
        .is_some_and(|t| t.project_permissions.can_push_code());
    let plus_btn = can_push.then(|| {
        Button::new("ov-repo-plus")
            .outline()
            .small()
            .icon(Icon::new(IconName::Plus).size_3p5())
            .dropdown_menu(move |menu, _, _| {
                let new_file = format!("{web_new}/-/new/{ref_new}");
                let new_branch = format!("{web_new}/-/branches/new");
                let st_tag = state_new_tag.clone();
                let tag_ref = cur_ref_for_tag.clone();
                menu.item(PopupMenuItem::new("New file (Web)").on_click(move |_, _, _| { let _ = safe_open_url(&new_file); }))
                    .item(PopupMenuItem::new("New branch (Web)").on_click(move |_, _, _| { let _ = safe_open_url(&new_branch); }))
                    .item(PopupMenuItem::new("New tag").on_click(move |_, _, cx| {
                        let r = (!tag_ref.is_empty()).then(|| tag_ref.clone());
                        st_tag.update(cx, |s, cx| s.open_new_tag(r, cx));
                    }))
            })
    });

    let code_btn = Button::new("ov-code-btn")
        .primary()
        .small()
        .label("Code ▾")
        .dropdown_menu(move |mut menu, _, _| {
            if let Some(ssh) = ssh_url.clone() {
                let st = state_copy.clone();
                menu = menu.item(PopupMenuItem::new("Copy Clone with SSH").on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(ssh.clone()));
                    st.update(cx, |s, cx| s.set_status("Copied SSH clone URL", cx));
                }));
            }
            if let Some(http) = http_url.clone() {
                let st = state_copy.clone();
                menu = menu.item(PopupMenuItem::new("Copy Clone with HTTPS").on_click(move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(http.clone()));
                    st.update(cx, |s, cx| s.set_status("Copied HTTPS clone URL", cx));
                }));
            }
            let z = zip_url.clone();
            let t = tar_url.clone();
            let w = web_base.clone();
            menu.separator()
                .item(PopupMenuItem::new("Download .zip").on_click(move |_, _, _| { let _ = safe_open_url(&z); }))
                .item(PopupMenuItem::new("Download .tar.gz").on_click(move |_, _, _| { let _ = safe_open_url(&t); }))
                .separator()
                .item(PopupMenuItem::new("Open repository in Web").on_click(move |_, _, _| { let _ = safe_open_url(&w); }))
        });

    let find_state = view.state.clone();
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .pb_3()
        .child(div().flex().items_center().gap_2().min_w_0().child(ref_dropdown).child(path_crumb))
        .child(
            div()
                .flex()
                .items_center()
                .gap_1p5()
                .flex_shrink_0()
                .children(plus_btn)
                .child(
                    Button::new("ov-find-file")
                        .outline()
                        .small()
                        .label("Find file")
                        .on_click(move |_, _, cx| {
                            find_state.update(cx, |s, cx| s.dispatch_command(ScreenCommand::OpenFindFile, cx));
                        }),
                )
                .child(code_btn),
        )
}
