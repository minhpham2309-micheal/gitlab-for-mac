use gpui_kit::{
    base::StyledExt as _,
    component::{
        button::{Button, ButtonCustomVariant, ButtonVariants as _},
        menu::{DropdownMenu as _, PopupMenuItem},
        ActiveTheme as _, Disableable as _, Icon, IconName,
    },
    div, px, rgb, Anchor, App, Context, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, TestSupportExt as _,
};

use crate::gitlab::{ArchiveFormat, Pipeline, RepoTag};

use super::super::super::arc_spinner::ArcSpinner;
use super::super::super::ci_icon::render_ci_status_icon;
use super::super::super::safe_url::safe_open_url;
use super::tags::TagsView;
use super::tags_rows::TagRowCtx;

/// Applies GitLab Studio's exact `32px` / `8px`-radius neutral default button fill
/// (`rgba(137, 136, 141, 0.40)` -> `0.64` hover in dark mode, clean outline in light mode).
pub(super) fn studio_neutral_button(btn: Button, dark: bool, cx: &App) -> Button {
    if dark {
        let base: Hsla = rgb(0x89888D).into();
        btn.custom(
            ButtonCustomVariant::new(cx)
                .color(base.opacity(0.50))
                .foreground(rgb(0xECEBEA).into())
                .hover(base.opacity(0.64))
                .active(base.opacity(0.76)),
        )
        .h(px(32.))
        .rounded_lg()
    } else {
        btn.outline().h(px(32.)).rounded_lg()
    }
}

pub(super) fn render_tag_row_actions(
    ix: usize,
    tag: &RepoTag,
    pipe: Option<&Pipeline>,
    ctx: &TagRowCtx<'_>,
    cx: &Context<TagsView>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let dark = theme.is_dark();
    let icon_fg = if dark { rgb(0xECEBEA).into() } else { theme.foreground };
    let st_pipe = ctx.state.clone();
    let enc_tag = urlencoding::encode(&tag.name).into_owned();
    let release_action = ctx.can_create.then(|| {
        ctx.project_web.map(|u| {
            let base = u.trim_end_matches('/');
            if tag.release.is_some() {
                ("Edit release", format!("{base}/-/releases/{enc_tag}/edit"))
            } else {
                ("Create release", format!("{base}/-/releases/new?tag_name={enc_tag}"))
            }
        })
    }).flatten();

    let pipe_el = match pipe {
        Some(p) => {
            let pid = p.id;
            let status_tip = format!("Pipeline: {}", p.status);
            Some(
                Button::new(SharedString::from(format!("tag-pipe-{ix}")))
                    .ghost().p_0().size(px(24.)).rounded_full().tooltip(status_tip)
                    .child(render_ci_status_icon(&p.status, 20., dark))
                    .on_click(move |_, _, cx| st_pipe.update(cx, |s, cx| s.open_pipeline(pid, cx)))
                    .into_any_element(),
            )
        }
        None if ctx.any_has_pipeline => Some(div().size(px(24.)).flex_shrink_0().into_any_element()),
        None => None,
    };

    let is_downloading = ctx.downloading_tag == Some(tag.name.as_str());
    let is_deleting = ctx.deleting_tag == Some(tag.name.as_str());
    let weak_dl = cx.entity().downgrade();
    let dl_tag = tag.name.clone();
    let dl_icon = if is_downloading {
        ArcSpinner::new().id(SharedString::from(format!("tag-dl-spin-{ix}"))).xsmall().into_any_element()
    } else {
        Icon::empty().path("icons/glab-download.svg").size_4().text_color(icon_fg).into_any_element()
    };
    let download_btn = studio_neutral_button(
        Button::new(SharedString::from(format!("tag-download-{ix}"))),
        dark,
        cx,
    )
    .w(px(50.)).pl_2().pr_1().tooltip("Download").disabled(is_downloading)
    .child(
        div().flex().items_center().justify_center().gap_0p5()
            .child(dl_icon)
            .child(Icon::new(IconName::ChevronDown).size_4().text_color(icon_fg)),
    )
    .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
        menu = menu.min_w(px(248.)).item(PopupMenuItem::label("Download source code"));
        for fmt in ArchiveFormat::ALL {
            let w = weak_dl.clone();
            let tag_name = dl_tag.clone();
            let item_id = SharedString::from(format!("tag-dl-{ix}-{}", fmt.ext()));
            menu = menu.item(
                PopupMenuItem::element(move |_, _| {
                    div().id(item_id.clone()).text_sm().child(fmt.label()).test_support()
                })
                .on_click(move |_, window, cx| {
                    let _ = w.update(cx, |v, cx| v.download_tag_archive(tag_name.clone(), fmt, window, cx));
                }),
            );
        }
        menu
    });

    let delete_btn = ctx.can_delete.then(|| {
        let allowed = !tag.protected || ctx.can_delete_protected;
        let disabled = !allowed || is_deleting;
        let tip = if !tag.protected {
            "Delete tag"
        } else if allowed {
            "Delete protected tag"
        } else {
            "You do not have permission to delete this protected tag"
        };
        let icon = if is_deleting {
            ArcSpinner::new().id(SharedString::from(format!("tag-del-spin-{ix}"))).xsmall().into_any_element()
        } else {
            let fg = if disabled { theme.muted_foreground.opacity(0.45) } else { icon_fg };
            Icon::empty().path("icons/glab-remove.svg").size_4().text_color(fg).into_any_element()
        };
        let tag_del = tag.clone();
        studio_neutral_button(Button::new(SharedString::from(format!("tag-delete-{ix}"))), dark, cx)
            .size(px(32.)).p_0().tooltip(tip).disabled(disabled).child(icon)
            .on_click(cx.listener(move |v, _, window, cx| v.open_delete_tag_dialog(tag_del.clone(), window, cx)))
    });

    div()
        .mt_1().flex().items_center().gap_2().flex_shrink_0()
        .children(pipe_el)
        .children(release_action.map(|(label, url)| {
            studio_neutral_button(Button::new(SharedString::from(format!("tag-release-action-{ix}"))), dark, cx)
                .px_3().font_semibold().label(label)
                .on_click(move |_, _, _| { let _ = safe_open_url(&url); })
        }))
        .child(download_btn)
        .children(delete_btn)
}
