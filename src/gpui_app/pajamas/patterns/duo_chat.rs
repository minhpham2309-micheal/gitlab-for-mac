//! GitLab Duo UI Kit (Chat Interface, CTA Button, Feedback Bar, Slash Command Menu).

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::animated_icons::{
    AnimatedIconProps, GlAnimatedDuoChatIcon, GlAnimatedLoaderIcon,
};
use crate::gpui_app::pajamas::components::{
    GlButton, GlButtonCategory, GlButtonSize, GlClipboardButton,
};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// GitLab Duo Call-to-Action button paired with `GlAnimatedDuoChatIcon`.
pub struct DuoCtaButton { id: ElementId, label: SharedString, active: bool, on_click: Option<ClickCb> }

impl DuoCtaButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self { id: id.into(), label: label.into(), active: false, on_click: None }
    }
    pub fn active(mut self, active: bool) -> Self { self.active = active; self }
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_click = Some(Rc::new(f)); self }
    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let icon = GlAnimatedDuoChatIcon::new(
            AnimatedIconProps::new(ElementId::NamedChild(self.id.clone().into(), "ico".into()), self.active)
                .size(GlIconSize::Px16).color(t.status_brand_icon.hsla()),
        ).render(cx);
        let mut el = div().id(self.id).px(px(SpacingScale::S3)).py(px(SpacingScale::S2))
            .rounded(BorderRadius::Md.px()).border_1().border_color(t.border_default.hsla())
            .bg(t.status_brand_bg.hsla()).text_color(t.status_brand_text.hsla())
            .text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Medium.weight())
            .flex().items_center().gap(px(SpacingScale::S2)).cursor_pointer()
            .child(icon).child(self.label);
        if let Some(cb) = self.on_click { el = el.on_click(move |ev, w, cx| cb(ev, w, cx)); }
        el.into_any_element()
    }
}

/// Slash command metadata for [`DuoSlashCommandMenu`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuoSlashCommand { pub command: &'static str, pub description: &'static str }

pub const DUO_SLASH_COMMANDS: &[DuoSlashCommand] = &[
    DuoSlashCommand { command: "/explain", description: "Explain the selected code or error" },
    DuoSlashCommand { command: "/tests", description: "Generate unit tests for the selection" },
    DuoSlashCommand { command: "/refactor", description: "Suggest cleaner refactorings" },
    DuoSlashCommand { command: "/fix", description: "Diagnose and propose a fix" },
    DuoSlashCommand { command: "/reset", description: "Reset conversation history" },
];

/// Return matching slash commands when `draft` starts with `/`.
pub fn filter_slash_commands(draft: &str) -> Vec<&'static DuoSlashCommand> {
    let trimmed = draft.trim_start();
    if !trimmed.starts_with('/') { return Vec::new(); }
    let needle = trimmed.to_ascii_lowercase();
    DUO_SLASH_COMMANDS.iter().filter(|c| c.command.starts_with(&needle)).collect()
}

type CmdSelectCb = Rc<dyn Fn(&'static str, &mut Window, &mut App)>;

/// Autocomplete menu for GitLab Duo slash commands.
pub struct DuoSlashCommandMenu { id: ElementId, draft: SharedString, on_select: Option<CmdSelectCb> }

impl DuoSlashCommandMenu {
    pub fn new(id: impl Into<ElementId>, draft: impl Into<SharedString>) -> Self {
        Self { id: id.into(), draft: draft.into(), on_select: None }
    }
    pub fn on_select(mut self, f: impl Fn(&'static str, &mut Window, &mut App) + 'static) -> Self { self.on_select = Some(Rc::new(f)); self }
    pub fn render(self, cx: &App) -> AnyElement {
        let matches = filter_slash_commands(self.draft.as_ref());
        if matches.is_empty() { return div().into_any_element(); }
        let t = cx.pajamas();
        let mut menu = div().id(self.id.clone()).w_full().rounded(BorderRadius::Md.px()).border_1()
            .border_color(t.border_default.hsla()).bg(t.bg_overlap.hsla()).p(px(4.0)).flex().flex_col().gap(px(2.0));
        for (ix, cmd) in matches.into_iter().enumerate() {
            let mut row = div().id(ElementId::NamedChild(self.id.clone().into(), format!("sc-{ix}").into()))
                .px(px(SpacingScale::S3)).py(px(6.0)).rounded(BorderRadius::Sm.px()).cursor_pointer()
                .hover(|s| s.bg(t.bg_subtle.hsla())).flex().items_center().justify_between().gap(px(SpacingScale::S3))
                .child(div().font_family("GitLab Mono").text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.status_brand_text.hsla()).child(cmd.command))
                .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(cmd.description));
            if let Some(cb) = self.on_select.clone() {
                let c = cmd.command;
                row = row.on_click(move |_, w, cx| cb(c, w, cx));
            }
            menu = menu.child(row);
        }
        menu.into_any_element()
    }
}

/// Helpful / Unhelpful rating state for [`DuoFeedbackBar`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DuoFeedbackVote { Helpful, Unhelpful }

type VoteCb = Rc<dyn Fn(DuoFeedbackVote, &mut Window, &mut App)>;

/// GitLab Duo response feedback bar (`thumbs-up` / `thumbs-down`).
pub struct DuoFeedbackBar { id: ElementId, vote: Option<DuoFeedbackVote>, on_vote: Option<VoteCb> }

impl DuoFeedbackBar {
    pub fn new(id: impl Into<ElementId>) -> Self { Self { id: id.into(), vote: None, on_vote: None } }
    pub fn vote(mut self, vote: Option<DuoFeedbackVote>) -> Self { self.vote = vote; self }
    pub fn on_vote(mut self, f: impl Fn(DuoFeedbackVote, &mut Window, &mut App) + 'static) -> Self { self.on_vote = Some(Rc::new(f)); self }
    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let mut up = GlButton::new(ElementId::NamedChild(self.id.clone().into(), "up".into())).icon("thumb-up")
            .category(if self.vote == Some(DuoFeedbackVote::Helpful) { GlButtonCategory::Secondary } else { GlButtonCategory::Tertiary })
            .size(GlButtonSize::Small);
        let mut down = GlButton::new(ElementId::NamedChild(self.id.into(), "dn".into())).icon("thumb-down")
            .category(if self.vote == Some(DuoFeedbackVote::Unhelpful) { GlButtonCategory::Secondary } else { GlButtonCategory::Tertiary })
            .size(GlButtonSize::Small);
        if let Some(cb) = self.on_vote {
            let cb2 = cb.clone();
            up = up.on_click(move |_, w, cx| cb(DuoFeedbackVote::Helpful, w, cx));
            down = down.on_click(move |_, w, cx| cb2(DuoFeedbackVote::Unhelpful, w, cx));
        }
        div().flex().items_center().gap(px(SpacingScale::S2))
            .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child("Was this helpful?"))
            .child(up.render(cx)).child(down.render(cx)).into_any_element()
    }
}

/// Author role & message payload for [`DuoChatPanel`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuoMessageRole { User, Assistant }

#[derive(Debug, Clone)]
pub struct DuoChatMessage { pub role: DuoMessageRole, pub text: SharedString, pub code_snippet: Option<SharedString> }

/// GitLab Duo Chat Interface panel (`design.gitlab.com/patterns/duo-chat`).
pub struct DuoChatPanel {
    id: ElementId, messages: Vec<DuoChatMessage>, draft: SharedString, is_typing: bool, on_reset: Option<ClickCb>,
}

impl DuoChatPanel {
    pub fn new(id: impl Into<ElementId>, messages: Vec<DuoChatMessage>) -> Self {
        Self { id: id.into(), messages, draft: SharedString::default(), is_typing: false, on_reset: None }
    }
    pub fn draft(mut self, draft: impl Into<SharedString>) -> Self { self.draft = draft.into(); self }
    pub fn typing(mut self, typing: bool) -> Self { self.is_typing = typing; self }
    pub fn on_reset(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_reset = Some(Rc::new(f)); self }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let mut reset_btn = GlButton::new(ElementId::NamedChild(self.id.clone().into(), "rst".into()))
            .label("Reset").category(GlButtonCategory::Tertiary).size(GlButtonSize::Small);
        if let Some(cb) = self.on_reset { reset_btn = reset_btn.on_click(move |ev, w, cx| cb(ev, w, cx)); }

        let mut stream = div().flex().flex_col().gap(px(SpacingScale::S3)).p(px(SpacingScale::S4));
        for (ix, m) in self.messages.into_iter().enumerate() {
            let is_user = m.role == DuoMessageRole::User;
            let mut bubble = div().max_w(px(460.0)).p(px(SpacingScale::S3)).rounded(BorderRadius::Lg.px())
                .bg(if is_user { t.status_info_bg.hsla() } else { t.bg_subtle.hsla() })
                .text_size(TypeScale::S200.px()).text_color(t.text_default.hsla()).flex().flex_col().gap(px(SpacingScale::S2))
                .child(m.text);
            if let Some(code) = m.code_snippet {
                bubble = bubble.child(
                    div().p(px(SpacingScale::S2)).rounded(BorderRadius::Md.px()).bg(t.bg_default.hsla())
                        .border_1().border_color(t.border_subtle.hsla()).flex().items_start().justify_between().gap(px(SpacingScale::S2))
                        .child(div().flex_1().font_family("GitLab Mono").text_size(TypeScale::S100.px()).child(code.clone()))
                        .child(GlClipboardButton::new(ElementId::NamedChild(self.id.clone().into(), format!("cp-{ix}").into()), code).render(cx)),
                );
            }
            if !is_user {
                bubble = bubble.child(DuoFeedbackBar::new(ElementId::NamedChild(self.id.clone().into(), format!("fb-{ix}").into())).render(cx));
            }
            stream = stream.child(div().w_full().flex().child(if is_user { div().ml_auto().child(bubble) } else { div().child(bubble) }));
        }
        if self.is_typing {
            stream = stream.child(
                div().flex().items_center().gap(px(SpacingScale::S2)).text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla())
                    .child(GlAnimatedLoaderIcon::new(AnimatedIconProps::new(ElementId::NamedChild(self.id.clone().into(), "typ".into()), true).size(GlIconSize::Px16)).render(cx))
                    .child("GitLab Duo is thinking…"),
            );
        }

        div().id(self.id.clone()).w_full().rounded(BorderRadius::Lg.px()).border_1()
            .border_color(t.border_default.hsla()).bg(t.bg_default.hsla()).flex().flex_col().overflow_hidden()
            .child(div().px(px(SpacingScale::S4)).py(px(SpacingScale::S3)).border_b_1().border_color(t.border_subtle.hsla())
                .flex().items_center().justify_between()
                .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child("GitLab Duo Chat"))
                .child(reset_btn.render(cx)))
            .child(stream)
            .child(div().px(px(SpacingScale::S3)).pb(px(SpacingScale::S3)).child(DuoSlashCommandMenu::new(ElementId::NamedChild(self.id.into(), "slash".into()), self.draft).render(cx)))
            .into_any_element()
    }
}
