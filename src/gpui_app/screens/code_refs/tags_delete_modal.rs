use gpui_kit::{
    base::StyledExt as _,
    component::{
        button::{Button, ButtonVariants as _},
        dialog::DialogFooter,
        input::{Input, InputEvent, InputState},
        ActiveTheme as _, Disableable as _, Sizable as _, WindowExt as _,
    },
    div, px, rgb, AppContext as _, Context, Focusable as _, InteractiveElement as _,
    ParentElement as _, Styled as _, TestSupportExt as _, Window,
};

use crate::gitlab::RepoTag;
use crate::nav::Screen;

use super::tags::TagsView;
use super::tags_manage::DeleteConfirmState;
use super::tags_row_actions::studio_neutral_button;

impl TagsView {
    pub(super) fn open_delete_tag_dialog(&mut self, tag: RepoTag, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_delete_tag(cx) || (tag.protected && !self.can_delete_protected_tag(cx)) { return; }
        let tab_id = self.tab_id;
        let st = self.state.read(cx);
        let Some(tab) = st.tab(tab_id) else { return; };
        let Some(project) = tab.project.as_ref() else { return; };
        let (h_ep, p_ep) = (st.host_epoch, tab.project_epoch);
        let host = st.active_host.as_ref().map(|h| h.hostname.clone()).unwrap_or_else(|| "GitLab".into());
        let project_path = project.path_with_namespace.clone();
        let (tag_name, is_protected) = (tag.name, tag.protected);

        let confirm_input = is_protected.then(|| {
            let input = cx.new(|cx| InputState::new(window, cx));
            input.focus_handle(cx).focus(window, cx);
            let expected = tag_name.clone();
            let sub = cx.subscribe_in(&input, window, move |this, inp, ev: &InputEvent, win, cx| match ev {
                InputEvent::Change => cx.refresh_windows(),
                InputEvent::PressEnter { .. } if inp.read(cx).value().as_str() == expected => {
                    win.close_dialog(cx);
                    if this.state.read(cx).is_confirm_context_valid(h_ep, tab_id, p_ep, Screen::Tags) {
                        this.execute_delete_tag(expected.clone(), true, win, cx);
                    }
                }
                _ => {}
            });
            self.manage.delete_confirm = Some(DeleteConfirmState { input: input.clone(), _sub: sub });
            input
        });
        if !is_protected { self.manage.delete_confirm = None; }

        let weak = cx.entity().downgrade();
        let weak_close = weak.clone();
        window.open_alert_dialog(cx, move |dialog, _, cx| {
            let theme = cx.theme();
            let dark = theme.is_dark();
            let mono = theme.mono_font_family.clone();
            let pill_bg = if dark { rgb(0x3A383D).into() } else { theme.secondary };
            let pill_fg = if dark { rgb(0xFFFFFF).into() } else { theme.foreground };
            let entered = confirm_input.as_ref().map(|i| i.read(cx).value().to_string()).unwrap_or_default();
            let can_confirm = !is_protected || entered == tag_name;
            let title = if is_protected { "Delete protected tag?" } else { "Delete tag?" };
            let lead = if is_protected {
                "You're about to permanently delete the protected tag"
            } else {
                "You're about to permanently delete the tag"
            };
            let confirm_label = if is_protected { "Delete protected tag" } else { "Delete tag" };
            let tag_pill = |name: &str| {
                div().px_1p5().py(px(2.)).rounded(px(4.)).bg(pill_bg)
                    .font_family(mono.clone()).font_bold().text_xs().text_color(pill_fg)
                    .child(name.to_string())
            };
            let (weak_ok, name_ok, inp_ok) = (weak.clone(), tag_name.clone(), confirm_input.clone());
            let weak_clr = weak_close.clone();

            let cancel_btn = studio_neutral_button(Button::new("delete-tag-cancel"), dark, cx)
                .px_3().font_semibold().label("Cancel")
                .on_click(|_, win, cx| win.close_dialog(cx));
            let confirm_btn = Button::new("delete-tag-confirm")
                .danger().h(px(32.)).px_3().rounded_lg().font_semibold()
                .label(confirm_label).disabled(!can_confirm)
                .on_click(move |_, win, cx| {
                    if is_protected && inp_ok.as_ref().is_none_or(|i| i.read(cx).value().as_str() != name_ok) {
                        return;
                    }
                    win.close_dialog(cx);
                    let _ = weak_ok.update(cx, |v, cx| {
                        if v.state.read(cx).is_confirm_context_valid(h_ep, tab_id, p_ep, Screen::Tags) {
                            v.execute_delete_tag(name_ok.clone(), is_protected, win, cx);
                        }
                    });
                });

            dialog
                .centered().width(px(512.)).rounded(px(16.)).close_button(true).title(title)
                .on_close(move |_, _, cx| {
                    let _ = weak_clr.update(cx, |v, _| { v.manage.delete_confirm = None; });
                })
                .child(
                    div().flex().flex_col().gap_3()
                        .child(
                            div().flex().flex_wrap().items_center().gap_1().text_sm().text_color(theme.foreground)
                                .child(lead).child(tag_pill(&tag_name)).child("This cannot be undone."),
                        )
                        .child(
                            div().px_2p5().py_1p5().rounded_md().bg(theme.muted).border_1().border_color(theme.border)
                                .font_family(mono.clone()).text_xs().text_color(theme.muted_foreground)
                                .child(format!("{host} · {project_path}")),
                        )
                        .children(confirm_input.as_ref().map(|inp| {
                            div().flex().flex_col().gap_1p5()
                                .child(
                                    div().flex().flex_wrap().items_center().gap_1().text_xs().text_color(theme.foreground)
                                        .child("Enter the following to confirm:").child(tag_pill(&tag_name)),
                                )
                                .child(div().id("delete-tag-input-wrap").child(Input::new(inp).small()).test_support())
                        })),
                )
                .footer(DialogFooter::new().gap_2().child(cancel_btn).child(confirm_btn))
        });
    }
}
