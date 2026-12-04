//! Project Overview README card rendered via Pajamas `GlCard` & hardened `GlMarkdown`.

use gpui_kit::{div, px, Context, IntoElement, ParentElement as _, Styled as _};

use crate::gitlab::RepoTreeEntry;
use crate::gpui_app::pajamas::{
    components::{GlButton, GlButtonCategory, GlButtonSize, GlCard, GlMarkdown},
    foundations::{GlIcon, GlIconSize, MarkdownScale, SpacingScale, TypeScale},
    tokens::ActivePajamasTokens as _,
};

use super::super::super::markdown::MarkdownProjectContext;
use super::ProjectOverviewView;

pub fn render_readme_card(
    readme_entry: &RepoTreeEntry,
    readme_text: &str,
    md_ctx: MarkdownProjectContext,
    cx: &mut Context<ProjectOverviewView>,
) -> impl IntoElement + use<> {
    let entry = readme_entry.clone();
    let t = cx.pajamas();
    let md = GlMarkdown::new(format!("ov-readme-{}", readme_entry.id), readme_text)
        .scale(MarkdownScale::Compact)
        .context(md_ctx)
        .render(cx);

    let header = div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(SpacingScale::S2))
                .text_size(TypeScale::S100.px())
                .text_color(t.text_default.hsla())
                .child(GlIcon::new("doc-text").size(GlIconSize::Px14).color(t.icon_subtle.hsla()).build(cx))
                .child(readme_entry.name.clone()),
        )
        .child(
            GlButton::new("ov-readme-open-src")
                .label("View source")
                .category(GlButtonCategory::Tertiary)
                .size(GlButtonSize::Small)
                .on_click(cx.listener(move |this, _, _, cx| this.open_file(&entry, cx)))
                .render(cx),
        );

    div()
        .w_full()
        .mt_4()
        .child(GlCard::new().id("ov-readme-card").header(header).child(md).render(cx))
}
