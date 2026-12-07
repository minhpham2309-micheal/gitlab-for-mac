use gpui_kit::{Action, Context, InteractiveElement as _, Stateful, Window};

use crate::nav::Screen;

use super::actions::*;
use super::confirm::{open_destructive_confirm, DestructiveConfirm};
use super::pajamas::components::{push_gl_toast, GlToast};
use super::safe_url::safe_open_url;
use super::shell::AppShell;
use super::shell_tab_actions::{
    attach_common_actions, attach_mouse_nav, attach_tab_actions, navigate_history,
};
use super::state::ScreenCommand;

fn on_go<A: Action>(
    el: Stateful<gpui_kit::Div>,
    screen: Screen,
    cx: &mut Context<AppShell>,
) -> Stateful<gpui_kit::Div> {
    el.on_action(cx.listener(move |this, _: &A, _, cx| {
        this.state().update(cx, |s, cx| s.set_screen(screen, cx));
    }))
}

fn on_cmd<A: Action>(
    el: Stateful<gpui_kit::Div>,
    cmd: ScreenCommand,
    cx: &mut Context<AppShell>,
) -> Stateful<gpui_kit::Div> {
    el.on_action(cx.listener(move |this, _: &A, _, cx| {
        this.state().update(cx, |s, cx| s.dispatch_command(cmd.clone(), cx));
    }))
}

fn on_ci_cmd<A: Action>(
    el: Stateful<gpui_kit::Div>,
    cmd: ScreenCommand,
    cx: &mut Context<AppShell>,
) -> Stateful<gpui_kit::Div> {
    el.on_action(cx.listener(move |this, _: &A, _, cx| {
        if this.state().read(cx).active_tab().project_permissions.can_run_pipelines() {
            this.state().update(cx, |s, cx| s.dispatch_command(cmd.clone(), cx));
        }
    }))
}

#[allow(clippy::too_many_arguments)]
fn confirm_cmd(
    shell: &AppShell,
    title: &str,
    action_label: &str,
    target: String,
    detail: &str,
    cmd: ScreenCommand,
    window: &mut Window,
    cx: &mut Context<AppShell>,
) {
    let st = shell.state().read(cx);
    let tab = st.active_tab();
    let (h_ep, tab_id, p_ep, screen) = (st.host_epoch, tab.id, tab.project_epoch, tab.screen);
    let (mr_iid, pipe_id, job_id) = (
        tab.summary.active_mr_iid,
        tab.summary.active_pipeline_id,
        tab.summary.active_job_id,
    );
    let host = st.active_host.as_ref().map(|h| h.hostname.clone()).unwrap_or_else(|| "unknown".into());
    let project = tab.project.as_ref().map(|p| p.path_with_namespace.clone()).unwrap_or_else(|| "none".into());
    let state = shell.state().clone();
    open_destructive_confirm(
        DestructiveConfirm {
            title: title.into(),
            action_label: action_label.into(),
            host,
            project,
            target,
            detail: detail.into(),
        },
        move |_, cx| {
            state.update(cx, |s, cx| {
                if !s.is_confirm_context_valid(h_ep, tab_id, p_ep, screen) {
                    return;
                }
                let Some(tab) = s.tab(tab_id) else { return; };
                let ok = match cmd {
                    ScreenCommand::MergeMr => tab.summary.active_mr_iid == mr_iid && tab.summary.can_merge_mr,
                    ScreenCommand::CloseMr => tab.summary.active_mr_iid == mr_iid && tab.summary.can_close_mr,
                    ScreenCommand::CancelPipeline => {
                        tab.summary.active_pipeline_id == pipe_id && tab.project_permissions.can_run_pipelines()
                    }
                    ScreenCommand::PlayJob => {
                        tab.summary.active_job_id == job_id && tab.project_permissions.can_run_pipelines()
                    }
                    _ => true,
                };
                if ok { s.dispatch_command_to_tab(tab_id, cmd.clone(), cx); }
            });
        },
        window,
        cx,
    );
}

pub fn attach_shell_actions(
    mut root: Stateful<gpui_kit::Div>,
    cx: &mut Context<AppShell>,
) -> Stateful<gpui_kit::Div> {
    root = attach_mouse_nav(attach_common_actions(attach_tab_actions(root, cx), cx), cx)
        .on_action(cx.listener(|this, _: &TogglePalette, w, cx| this.toggle_palette(w, cx)))
        .on_action(cx.listener(|this, _: &DismissOverlay, w, cx| {
            if !this.dismiss_top_overlay(w, cx) {
                this.state().update(cx, |s, cx| s.dispatch_command(ScreenCommand::ClearLogSearch, cx));
            }
        }))
        .on_action(cx.listener(|this, _: &ToggleSidebar, _, cx| {
            this.state().update(cx, |s, cx| s.toggle_sidebar(cx));
        }))
        .on_action(cx.listener(|this, _: &ToggleRightPanel, _, cx| {
            this.toggle_right_panel(cx);
        }))
        .on_action(cx.listener(|this, _: &AddAccount, _, cx| {
            this.state().update(cx, |s, cx| s.open_add_account(cx));
        }))
        .on_action(cx.listener(|this, _: &SignOut, _, cx| {
            this.state().update(cx, |s, cx| s.sign_out(false, cx));
        }))
        .on_action(cx.listener(|this, _: &OpenInBrowser, window, cx| {
            let url = this.state().read(cx).active_tab().summary.active_web_url.clone();
            if let Some(url) = url {
                match safe_open_url(&url) {
                    Ok(msg) => this.state().update(cx, |s, cx| s.set_status(msg, cx)),
                    Err(err) => {
                        push_gl_toast(GlToast::danger(err.clone()), window, cx);
                        this.state().update(cx, |s, cx| s.set_status(err, cx));
                    }
                }
            }
        }));

    root = on_go::<GoProjects>(root, Screen::Projects, cx);
    root = on_go::<GoGroups>(root, Screen::Groups, cx);
    root = on_go::<GoOverview>(root, Screen::ProjectOverview, cx);
    root = on_go::<GoActivity>(root, Screen::Activity, cx);
    root = on_go::<GoMembers>(root, Screen::Members, cx);
    root = on_go::<GoLabels>(root, Screen::Labels, cx);
    root = on_go::<GoRepository>(root, Screen::Repository, cx);
    root = on_go::<GoPipelines>(root, Screen::Pipelines, cx);
    root = on_go::<GoMergeRequests>(root, Screen::MergeRequests, cx);
    root = on_go::<GoBranches>(root, Screen::Branches, cx);
    root = on_go::<GoTags>(root, Screen::Tags, cx);
    root = on_go::<GoCommits>(root, Screen::Commits, cx);
    root = on_go::<GoIssues>(root, Screen::Issues, cx);
    root = on_go::<GoTodos>(root, Screen::Todos, cx);
    root = on_go::<GoReleases>(root, Screen::Releases, cx);
    root = on_go::<GoSchedules>(root, Screen::Schedules, cx);
    root = on_go::<GoRunners>(root, Screen::Runners, cx);
    root = on_go::<GoSearch>(root, Screen::Search, cx);
    root = on_go::<GoConsole>(root, Screen::Console, cx);
    root = on_go::<GoPreferences>(root, Screen::Preferences, cx);

    root = root
        .on_action(cx.listener(|this, _: &OpenFindFile, w, cx| this.open_find_file(w, cx)))
        .on_action(cx.listener(|this, _: &NavBack, w, cx| navigate_history(this, false, w, cx)))
        .on_action(cx.listener(|this, _: &NavForward, w, cx| navigate_history(this, true, w, cx)))
        .on_action(cx.listener(|this, _: &FocusLogSearch, _, cx| {
            if !this.has_overlay_open(cx) {
                this.state().update(cx, |s, cx| s.dispatch_command(ScreenCommand::FocusLogSearch, cx));
            }
        }));
    root = on_cmd::<RefreshScreen>(root, ScreenCommand::Refresh, cx);
    root = on_cmd::<ToggleFollowLog>(root, ScreenCommand::ToggleFollowLog, cx);
    root = on_cmd::<LogFindNext>(root, ScreenCommand::LogFindNext, cx);
    root = on_cmd::<LogFindPrev>(root, ScreenCommand::LogFindPrev, cx);
    root = on_cmd::<CopyFullLog>(root, ScreenCommand::CopyFullLog, cx);
    root = on_ci_cmd::<RunPipelineAction>(root, ScreenCommand::RunPipeline, cx);
    root = on_ci_cmd::<RetryPipelineAction>(root, ScreenCommand::RetryPipeline, cx);
    root = on_ci_cmd::<RetryJobAction>(root, ScreenCommand::RetryJob, cx);
    root = on_ci_cmd::<CancelJobAction>(root, ScreenCommand::CancelJob, cx);
    root = on_cmd::<DownloadArtifactsAction>(root, ScreenCommand::DownloadArtifacts, cx);

    root.on_action(cx.listener(|this, _: &ApproveMrAction, _, cx| {
        if this.state().read(cx).active_tab().summary.can_approve_mr {
            this.state().update(cx, |s, cx| s.dispatch_command(ScreenCommand::ApproveMr, cx));
        }
    }))
    .on_action(cx.listener(|this, _: &CancelPipelineAction, w, cx| {
        let st = this.state().read(cx);
        let tab = st.active_tab();
        if !tab.project_permissions.can_run_pipelines() || !tab.summary.active_pipeline_live { return; }
        let target = tab.summary.active_pipeline_label.clone().unwrap_or_else(|| "selected pipeline".into());
        confirm_cmd(this, "Cancel pipeline", "Cancel pipeline", target, "Cancel the running pipeline and stop pending jobs.", ScreenCommand::CancelPipeline, w, cx);
    }))
    .on_action(cx.listener(|this, _: &PlayJobAction, w, cx| {
        let st = this.state().read(cx);
        let tab = st.active_tab();
        if !tab.project_permissions.can_run_pipelines() || !tab.summary.active_job_manual { return; }
        let target = tab.summary.active_job_label.clone().unwrap_or_else(|| "selected manual job".into());
        confirm_cmd(this, "Play manual job", "Play job", target, "Trigger execution of this manual CI job.", ScreenCommand::PlayJob, w, cx);
    }))
    .on_action(cx.listener(|this, _: &MergeMrAction, w, cx| {
        let sum = &this.state().read(cx).active_tab().summary;
        if !sum.can_merge_mr { return; }
        let target = sum.active_mr_label.clone().unwrap_or_else(|| "selected MR".into());
        confirm_cmd(this, "Merge merge request", "Merge", target, "Merge the active merge request into its target branch.", ScreenCommand::MergeMr, w, cx);
    }))
    .on_action(cx.listener(|this, _: &CloseMrAction, w, cx| {
        let sum = &this.state().read(cx).active_tab().summary;
        if !sum.can_close_mr { return; }
        let target = sum.active_mr_label.clone().unwrap_or_else(|| "selected MR".into());
        confirm_cmd(this, "Close merge request", "Close MR", target, "Close this merge request without merging.", ScreenCommand::CloseMr, w, cx);
    }))
}
