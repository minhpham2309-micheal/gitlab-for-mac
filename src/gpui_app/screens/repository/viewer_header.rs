use gpui_kit::{
    div, ClipboardItem, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _, TestSupportExt as _, Window,
};

use crate::gitlab::time_util::format_relative;
use crate::gitlab::RepoBlobKind;

use super::super::super::avatar::render_avatar;
use super::super::super::diff_hl::language_from_path;
use super::super::super::pajamas::{
    components::{
        GlBreadcrumb, GlBreadcrumbItem, GlBreadcrumbSize, GlButton, GlButtonCategory, GlButtonSize,
    },
    foundations::{BorderRadius, FontWeightToken, GlIcon, GlIconSize, TypeScale},
    tokens::ActivePajamasTokens as _,
};
use super::super::super::safe_url::safe_open_url;
use super::super::super::state::ScreenCommand;
use super::RepositoryView;

pub fn format_bytes(n: usize) -> String {
    if n < 1024 { format!("{n} B") }
    else if n < 1024 * 1024 { format!("{:.1} KiB", n as f64 / 1024.0) }
    else { format!("{:.2} MiB", n as f64 / (1024.0 * 1024.0)) }
}

pub fn is_markdown_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".md") || lower.ends_with(".markdown")
}

pub fn encode_web_blob_url(web_url: &str, git_ref: &str, path: &str) -> String {
    let encoded_path = path.trim_start_matches('/').split('/')
        .map(|seg| urlencoding::encode(seg).into_owned())
        .collect::<Vec<_>>().join("/");
    format!("{}/-/blob/{}/{}", web_url.trim_end_matches('/'), urlencoding::encode(git_ref), encoded_path)
}

pub fn render_viewer_header(
    view: &RepositoryView,
    window: &mut Window,
    cx: &mut Context<RepositoryView>,
) -> impl IntoElement + use<> {
    let has_file = view.active_path.is_some();
    let path = view.active_path.clone().unwrap_or_default();
    let basename = path.rsplit('/').next().unwrap_or(&path).to_string();
    let is_md = has_file && is_markdown_path(&path);
    let is_text = matches!(view.active_blob.as_ref().map(|b| &b.kind), Some(RepoBlobKind::Text(_)));
    let lang = language_from_path(&path);
    let git_ref = view.active_ref.clone();
    let web_url = has_file
        .then(|| {
            view.state
                .read(cx)
                .tab(view.tab_id)
                .and_then(|t| t.project.as_ref())
                .map(|p| encode_web_blob_url(&p.web_url, &git_ref, &path))
        })
        .flatten();

    let commit_banner = view.file_last_commit.as_ref().map(|c| {
        let av = render_avatar(None, &c.author_name, gpui_kit::px(24.), None, cx);
        let rel = c.timestamp().map(format_relative).unwrap_or_default();
        let sub = if rel.is_empty() { c.author_name.clone() } else { format!("{} authored {rel}", c.author_name) };
        let short = c.display_short_id().to_string();
        let full_sha = c.id.clone();
        let (st_copy, st_hist, r_hist, p_hist) = (view.state.clone(), view.state.clone(), git_ref.clone(), path.clone());
        let t = cx.pajamas();
        div()
            .id("repo-file-commit-banner")
            .mx_3().mt_2p5().px_3p5().py_2p5().rounded(BorderRadius::Lg.px()).bg(t.bg_subtle.hsla())
            .border_1().border_color(t.border_default.hsla()).flex().items_center().justify_between().gap_3()
            .child(
                div().flex_1().min_w_0().flex().items_center().gap_2p5()
                    .child(av)
                    .child(
                        div().flex_1().min_w_0().flex().flex_col().gap_0p5()
                            .child(div().text_size(TypeScale::S100.px()).font_weight(FontWeightToken::Bold.weight()).text_color(t.text_default.hsla()).truncate().child(c.title.clone()))
                            .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).truncate().child(sub)),
                    ),
            )
            .child(
                div().flex().items_center().gap_1p5().flex_shrink_0()
                    .child(
                        GlButton::new("repo-commit-copy-sha").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
                            .icon("copy-to-clipboard").label(short).tooltip("Copy commit SHA")
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(full_sha.clone()));
                                st_copy.update(cx, |s, cx| s.set_status("Copied commit SHA", cx));
                            }).render_focusable(window, cx),
                    )
                    .child(
                        GlButton::new("repo-commit-history").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
                            .label("History")
                            .on_click(move |_, _, cx| {
                                st_hist.update(cx, |s, cx| s.open_commit_history(Some(r_hist.clone()), Some(p_hist.clone()), None, cx));
                            }).render_focusable(window, cx),
                    ),
            )
            .test_support()
    });

    let toggle_tip = if view.show_tree { "Hide file tree" } else { "Show file tree" };
    let toggle_btn = GlButton::new("repo-toggle-tree")
        .category(GlButtonCategory::Tertiary)
        .size(GlButtonSize::Small)
        .icon("sidebar")
        .tooltip(toggle_tip)
        .aria_label(toggle_tip)
        .on_click(cx.listener(|this, _, _, cx| { this.show_tree = !this.show_tree; cx.notify(); }))
        .render_focusable(window, cx);

    let trail = has_file.then(|| {
        let segs: Vec<&str> = path.split('/').collect();
        let last = segs.len().saturating_sub(1);
        let mut items = Vec::with_capacity(segs.len());
        let mut targets: Vec<(SharedString, Option<String>)> = Vec::with_capacity(segs.len());
        let mut acc = String::new();
        for (ix, seg) in segs.into_iter().enumerate() {
            if !acc.is_empty() { acc.push('/'); }
            acc.push_str(seg);
            let id: SharedString = format!("repo-crumb-{ix}").into();
            items.push(GlBreadcrumbItem::new(id.clone(), seg.to_string()));
            targets.push((id, (ix != last).then(|| acc.clone())));
        }
        let (st, target_ref) = (view.state.clone(), git_ref.clone());
        GlBreadcrumb::new("repo-file-gl-breadcrumb", items)
            .size(GlBreadcrumbSize::Sm)
            .max_visible(5)
            .preserve_item_ids(true)
            .on_select(move |item, _, _, cx| {
                match targets.iter().find(|(id, _)| *id == item.id).map(|(_, dir)| dir) {
                    Some(Some(dir)) => st.update(cx, |s, cx| s.open_overview_ref(target_ref.clone(), dir.clone(), cx)),
                    Some(None) => st.update(cx, |s, cx| s.dispatch_command(ScreenCommand::Refresh, cx)),
                    None => {}
                }
            })
            .render(window, cx)
    });

    let crumb = div().flex().items_center().gap_1p5().min_w_0().overflow_hidden()
        .child(toggle_btn)
        .children(trail);

    let meta_text = view.active_blob.as_ref().map(|b| {
        let lines = match &b.kind { RepoBlobKind::Text(t) => format!("{} lines · ", t.lines().count()), _ => String::new() };
        format!("{lines}{} · {lang}", format_bytes(b.size_bytes))
    });

    let (copy_path, copy_state, copy_body_state) = (path.clone(), view.state.clone(), view.state.clone());
    let copy_body = view.active_blob.as_ref().and_then(|b| match &b.kind { RepoBlobKind::Text(t) => Some(t.clone()), _ => None });
    let (hist_state, hist_ref, hist_path) = (view.state.clone(), git_ref, path);
    let copy_path_btn = has_file.then(|| {
        GlButton::new("repo-copy-path").category(GlButtonCategory::Tertiary).size(GlButtonSize::Small)
            .label("Copy path")
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copy_path.clone()));
                copy_state.update(cx, |s, cx| s.set_status("Copied file path", cx));
            }).render_focusable(window, cx)
    });
    let file_hist_btn = (has_file && view.file_last_commit.is_none()).then(|| {
        GlButton::new("repo-file-history").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
            .label("History")
            .on_click(move |_, _, cx| {
                hist_state.update(cx, |s, cx| s.open_commit_history(Some(hist_ref.clone()), Some(hist_path.clone()), None, cx));
            }).render_focusable(window, cx)
    });
    let web_btn = web_url.map(|url| {
        GlButton::new("repo-open-web").category(GlButtonCategory::Tertiary).size(GlButtonSize::Small)
            .icon("external-link").tooltip("Open in GitLab Web").aria_label("Open in GitLab Web")
            .on_click(move |_, _, _| { let _ = safe_open_url(&url); }).render_focusable(window, cx)
    });
    let md_btn = is_md.then(|| {
        GlButton::new("repo-md-toggle").category(GlButtonCategory::Secondary).size(GlButtonSize::Small)
            .label(if view.markdown_preview { "Source" } else { "Preview" })
            .on_click(cx.listener(|this, _, _, cx| { this.markdown_preview = !this.markdown_preview; cx.notify(); })).render_focusable(window, cx)
    });
    let wrap_btn = is_text.then(|| {
        GlButton::new("repo-wrap-toggle").category(GlButtonCategory::Tertiary).size(GlButtonSize::Small)
            .label(if view.soft_wrap { "No wrap" } else { "Wrap" })
            .on_click(cx.listener(|this, _, window, cx| this.toggle_wrap(window, cx))).render_focusable(window, cx)
    });
    let find_btn = is_text.then(|| {
        GlButton::new("repo-find-in-file").category(GlButtonCategory::Tertiary).size(GlButtonSize::Small)
            .icon("search").tooltip("Find in file").aria_label("Find in file")
            .on_click(cx.listener(|this, _, _, cx| this.open_in_file_search(cx))).render_focusable(window, cx)
    });
    let copy_file_btn = copy_body.map(|body| {
        GlButton::new("repo-copy-file").category(GlButtonCategory::Tertiary).size(GlButtonSize::Small)
            .icon("copy-to-clipboard").tooltip("Copy file contents").aria_label("Copy file contents")
            .on_click(move |_, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(body.clone()));
                copy_body_state.update(cx, |s, cx| s.set_status("Copied file contents", cx));
            }).render_focusable(window, cx)
    });
    let t = cx.pajamas();

    let top_crumb_bar = div()
        .w_full().px_3().py_2().border_b_1().border_color(t.border_subtle.hsla())
        .flex().items_center().justify_between().gap_2()
        .child(crumb)
        .child(
            div().flex().items_center().gap_1().flex_shrink_0()
                .children(copy_path_btn)
                .children(file_hist_btn)
                .children(web_btn),
        );

    let file_card_head = has_file.then(|| {
        div()
            .id("repo-blob-card-header")
            .mx_3().mt_2p5().px_3p5().py_2().rounded_t(BorderRadius::Lg.px()).bg(t.bg_subtle.hsla())
            .border_1().border_color(t.border_default.hsla()).flex().items_center().justify_between().gap_2()
            .child(
                div().flex().items_center().gap_2().min_w_0()
                    .child(GlIcon::new("doc-text").size(GlIconSize::Px16).color(t.icon_subtle.hsla()).build(cx))
                    .child(div().text_size(TypeScale::S100.px()).font_weight(FontWeightToken::Bold.weight()).text_color(t.text_default.hsla()).truncate().child(basename))
                    .children(meta_text.map(|m| div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(m))),
            )
            .child(
                div().flex().items_center().gap_1().flex_shrink_0()
                    .children(md_btn)
                    .children(wrap_btn)
                    .children(find_btn)
                    .children(copy_file_btn),
            )
            .test_support()
    });

    div().w_full().flex().flex_col().child(top_crumb_bar).children(commit_banner).children(file_card_head)
}
