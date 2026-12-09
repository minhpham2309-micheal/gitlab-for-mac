use gpui_kit::{
    component::{
        command::{Command, CommandGroup, CommandItem, CommandState},
        Disableable as _, Icon,
    },
    div, px, Action, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::nav::Screen;

use super::actions::*;
use super::pajamas::{
    foundations::{BorderRadius, ShadowLevel},
    motion::{presets::{enter_fade, enter_fade_slide_y}, DurationToken},
    tokens::ActivePajamasTokens as _,
};
use super::sidebar::screen_icon_name;
use super::state::AppState;

fn pajamas_icon(name: &'static str) -> Icon {
    Icon::empty().path(format!("pajamas/icons/{name}.svg"))
}

fn nav_item(label: &str, icon_name: &'static str, kw: &[&str], disabled: bool, act: impl Action) -> CommandItem {
    CommandItem::new()
        .label(label.to_string())
        .icon(pajamas_icon(icon_name))
        .keywords(kw.iter().copied())
        .disabled(disabled)
        .action(Box::new(act))
}

fn screen_cmd(label: &str, screen: Screen, kw: &[&str], disabled: bool, act: impl Action) -> CommandItem {
    nav_item(label, screen_icon_name(screen), kw, disabled, act)
}

fn act_item(label: &str, disabled: bool, act: impl Action) -> CommandItem {
    CommandItem::new()
        .label(label.to_string())
        .disabled(disabled)
        .action(Box::new(act))
}

pub fn render_palette_overlay<F: Fn(&mut Window, &mut App) + Clone + 'static>(
    cmd_state: &Entity<CommandState>,
    state: &Entity<AppState>,
    on_close: F,
    cx: &App,
) -> impl IntoElement + use<F> {
    let st = state.read(cx);
    let tab = st.active_tab();
    let dark = cx.pajamas_is_dark();
    let t = cx.pajamas();
    let no_proj = tab.project.is_none();
    let can_ci = !no_proj && tab.project_permissions.can_run_pipelines();
    let no_pipe_live = !tab.summary.active_pipeline_live;
    let no_job = !tab.summary.has_active_job;
    let no_job_manual = !tab.summary.active_job_manual;
    let can_approve_mr = tab.summary.can_approve_mr;
    let can_merge_mr = tab.summary.can_merge_mr;
    let can_close_mr = tab.summary.can_close_mr;
    let no_url = tab.summary.active_web_url.is_none();
    let no_back = !st.can_go_back();
    let no_fwd = !st.can_go_forward();
    let no_close_tab = st.tabs.len() == 1 && tab.is_blank_launcher();
    let no_reopen_tab = st.closed_tabs.is_empty();
    let single_tab = st.tabs.len() <= 1;

    let tabs_group = CommandGroup::new()
        .label("Tabs")
        .item(nav_item("New tab (⌘T)", "plus", &["tab", "open", "repo"], false, NewTab))
        .item(nav_item("Close tab (⌘W)", "close", &["tab", "close"], no_close_tab, CloseTab))
        .item(nav_item("Reopen closed tab (⌘⇧T)", "retry", &["tab", "undo", "reopen"], no_reopen_tab, ReopenClosedTab))
        .item(nav_item("Next tab (⌃Tab)", "arrow-right", &["tab", "cycle", "switch"], single_tab, NextTab))
        .item(nav_item("Previous tab (⌃⇧Tab)", "arrow-left", &["tab", "cycle", "switch"], single_tab, PrevTab));

    let nav_group = CommandGroup::new()
        .label("Navigation")
        .item(nav_item("Go back (⌘[)", "arrow-left", &["back", "previous", "history"], no_back, NavBack))
        .item(nav_item("Go forward (⌘])", "arrow-right", &["forward", "next", "history"], no_fwd, NavForward))
        .item(screen_cmd("Projects", Screen::Projects, &["repos", "switch"], false, GoProjects))
        .item(screen_cmd("Groups", Screen::Groups, &["subgroups", "namespaces", "org"], false, GoGroups))
        .item(screen_cmd("Project overview", Screen::ProjectOverview, &["home", "files", "readme"], no_proj, GoOverview))
        .item(screen_cmd("Activity", Screen::Activity, &["manage", "events", "feed"], no_proj, GoActivity))
        .item(screen_cmd("Members", Screen::Members, &["manage", "team", "roles", "invite"], no_proj, GoMembers))
        .item(screen_cmd("Labels", Screen::Labels, &["manage", "tags", "categories"], no_proj, GoLabels))
        .item(screen_cmd("Repository / Source", Screen::Repository, &["code", "source", "files"], no_proj, GoRepository))
        .item(nav_item("Find file (⌘O)", "search", &["quick open", "fuzzy", "tree"], no_proj, OpenFindFile))
        .item(screen_cmd("To-Do List", Screen::Todos, &["inbox"], false, GoTodos))
        .item(screen_cmd("Pipelines", Screen::Pipelines, &["ci", "jobs"], no_proj, GoPipelines))
        .item(screen_cmd("Merge requests", Screen::MergeRequests, &["mr", "diff"], no_proj, GoMergeRequests))
        .item(screen_cmd("Branches", Screen::Branches, &["git", "refs"], no_proj, GoBranches))
        .item(screen_cmd("Tags", Screen::Tags, &["git", "refs"], no_proj, GoTags))
        .item(screen_cmd("Commits", Screen::Commits, &["history", "log"], no_proj, GoCommits))
        .item(screen_cmd("Work items", Screen::Issues, &["plan", "issues"], no_proj, GoIssues))
        .item(screen_cmd("Releases", Screen::Releases, &["tags"], no_proj, GoReleases))
        .item(screen_cmd("Pipeline schedules", Screen::Schedules, &["cron"], no_proj, GoSchedules))
        .item(screen_cmd("Runners", Screen::Runners, &[], no_proj, GoRunners))
        .item(screen_cmd("Code search", Screen::Search, &[], no_proj, GoSearch))
        .item(screen_cmd("glab console", Screen::Console, &["cli"], false, GoConsole))
        .item(screen_cmd("Preferences", Screen::Preferences, &["settings", "font", "theme", "ui"], false, GoPreferences));

    let mut ci_group = CommandGroup::new().label("Pipeline & Job Actions");
    if can_ci {
        ci_group = ci_group
            .item(act_item("Run pipeline", no_proj, RunPipelineAction))
            .item(act_item("Retry pipeline", no_proj, RetryPipelineAction))
            .item(act_item("Cancel pipeline", no_pipe_live, CancelPipelineAction))
            .item(act_item("Retry job", no_job, RetryJobAction))
            .item(act_item("Cancel job", no_job, CancelJobAction))
            .item(act_item("Play manual job", no_job_manual, PlayJobAction));
    }
    ci_group = ci_group
        .item(act_item("Toggle follow log", no_job, ToggleFollowLog))
        .item(act_item("Copy full log", no_job, CopyFullLog))
        .item(act_item("Download job artifacts", no_job, DownloadArtifactsAction));

    let has_mr_actions = can_approve_mr || can_merge_mr || can_close_mr;
    let mut mr_group = CommandGroup::new().label("Merge Request Actions");
    if can_approve_mr {
        mr_group = mr_group.item(act_item("Approve merge request", false, ApproveMrAction));
    }
    if can_merge_mr {
        mr_group = mr_group.item(act_item("Merge merge request", false, MergeMrAction));
    }
    if can_close_mr {
        mr_group = mr_group.item(act_item("Close merge request", false, CloseMrAction));
    }

    let tools_group = CommandGroup::new()
        .label("Tools")
        .item(act_item("Refresh current screen", false, RefreshScreen))
        .item(act_item("Open active item in browser", no_url, OpenInBrowser))
        .item(act_item("Toggle sidebar", false, ToggleSidebar))
        .item(act_item("Toggle workspace side panel (⌘⇧\\)", false, ToggleRightPanel))
        .item(act_item("Toggle dark / light theme (⌘⇧D)", false, ToggleTheme))
        .item(act_item("Increase UI font size (⌘+)", false, ZoomIn))
        .item(act_item("Decrease UI font size (⌘-)", false, ZoomOut))
        .item(act_item("Reset UI font size (⌘0)", false, ZoomReset))
        .item(act_item("Check for updates", false, CheckForUpdates))
        .item(act_item("Pajamas Design System Catalog", false, OpenPajamasCatalog))
        .item(act_item("Add / Switch account", false, AddAccount))
        .item(act_item("Sign out", false, SignOut));

    let (close_cancel, close_confirm, close_backdrop) = (on_close.clone(), on_close.clone(), on_close);

    let mut command = Command::new(cmd_state)
        .bordered(false)
        .placeholder("Type a command or jump to screen…")
        .highlight_matches(true)
        .max_h(px(380.))
        .group(tabs_group)
        .group(nav_group)
        .group(ci_group);
    if has_mr_actions {
        command = command.group(mr_group);
    }
    command = command
        .group(tools_group)
        .on_confirm(move |_, window, cx| close_confirm(window, cx))
        .on_cancel(move |window, cx| close_cancel(window, cx));

    let card = enter_fade_slide_y(
        "command-palette-enter",
        div()
            .id("command-palette-card")
            .relative()
            .w(px(560.))
            .rounded(BorderRadius::Xl2.px())
            .border_1()
            .border_color(t.border_default.hsla())
            .shadow(ShadowLevel::Lg.box_shadows(dark))
            .bg(t.bg_overlap.hsla())
            .overflow_hidden()
            .on_click(|_, _, cx| cx.stop_propagation())
            .child(command),
        -14.0,
        DurationToken::Medium,
        cx,
    );

    enter_fade(
        "command-palette-bg-enter",
        div()
            .id("command-palette-backdrop")
            .absolute()
            .inset_0()
            .flex()
            .items_start()
            .justify_center()
            .pt(px(88.))
            .bg(t.bg_overlay.hsla())
            .on_click(move |_, window, cx| close_backdrop(window, cx))
            .child(card),
        DurationToken::Fast,
        cx,
    )
}
