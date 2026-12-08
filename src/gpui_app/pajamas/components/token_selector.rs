//! Pajamas `GlTokenSelector` multi-token field (`8px` radius, live keyboard input, suggestions, Backspace).

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ElementId, Entity, FocusHandle, InteractiveElement as _,
    IntoElement as _, KeyDownEvent, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{BorderRadius, FocusRing, SpacingScale, TypeScale};
use crate::gpui_app::pajamas::tokens::{require_token_color, token_keys as k, ActivePajamasTokens as _};

use super::{child_id, keyed_focus_handle, token::GlToken};

/// Pure keyboard & selection state machine for [`GlTokenSelector`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GlTokenSelectorState {
    pub selected: Vec<String>,
    pub query: String,
    pub suggestions: Vec<String>,
}

impl GlTokenSelectorState {
    pub fn add_token(&mut self, token: impl Into<String>) -> bool {
        let val = token.into().trim().to_string();
        if val.is_empty() || self.selected.contains(&val) { return false; }
        self.selected.push(val);
        self.query.clear();
        true
    }

    pub fn remove_token(&mut self, token: &str) -> bool {
        let Some(pos) = self.selected.iter().position(|t| t == token) else { return false; };
        self.selected.remove(pos);
        true
    }

    /// Keyboard Backspace handler: deletes last char of query, or removes last token when empty.
    pub fn handle_backspace(&mut self) -> Option<String> {
        if !self.query.is_empty() { self.query.pop(); None } else { self.selected.pop() }
    }

    pub fn matching_suggestions(&self) -> Vec<&str> {
        let q = self.query.trim().to_ascii_lowercase();
        self.suggestions
            .iter()
            .filter(|s| !self.selected.contains(s) && (q.is_empty() || s.to_ascii_lowercase().contains(&q)))
            .map(String::as_str)
            .collect()
    }
}

type TokenCb = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Pajamas multi-token input bar (`8px` radius, live typing, suggestions, Backspace token removal).
#[derive(Clone)]
pub struct GlTokenSelector {
    id: ElementId,
    state: GlTokenSelectorState,
    placeholder: SharedString,
    show_suggestions: bool,
    focus_handle: Option<FocusHandle>,
    on_add: Option<TokenCb>,
    on_remove: Option<TokenCb>,
}

impl GlTokenSelector {
    pub fn new(id: impl Into<ElementId>, state: GlTokenSelectorState) -> Self {
        Self {
            id: id.into(), state, placeholder: SharedString::from("Select tokens..."),
            show_suggestions: false, focus_handle: None, on_add: None, on_remove: None,
        }
    }

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self { self.placeholder = text.into(); self }
    pub fn show_suggestions(mut self, show: bool) -> Self { self.show_suggestions = show; self }
    pub fn focus_handle(mut self, fh: FocusHandle) -> Self { self.focus_handle = Some(fh); self }
    pub fn on_add(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_add = Some(Rc::new(f)); self
    }
    pub fn on_remove(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f)); self
    }

    /// Render an interactive token selector with live typing, Backspace removal, and suggestion dropdown.
    pub fn render_interactive(mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        let initial = self.state.clone();
        let live: Entity<GlTokenSelectorState> = window.use_keyed_state(child_id(&self.id, "live"), cx, |_, _| initial);
        // Sync updated external suggestions into keyed state so dynamic suggestion lists stay fresh.
        if live.read(cx).suggestions != self.state.suggestions {
            let next_suggestions = self.state.suggestions.clone();
            live.update(cx, |s, _| s.suggestions = next_suggestions);
        }
        let open_st: Entity<bool> = window.use_keyed_state(child_id(&self.id, "open"), cx, |_, _| self.show_suggestions);
        let fh = keyed_focus_handle(&self.id, "fh", self.focus_handle.take(), window, cx);
        let host_id = child_id(&self.id, "host");

        let (live_add, on_add_ext) = (live.clone(), self.on_add.clone());
        let (live_rm, on_rm_ext) = (live.clone(), self.on_remove.clone());
        let (live_key, open_key, open_out, on_add_k, on_rm_k) =
            (live.clone(), open_st.clone(), open_st.clone(), self.on_add, self.on_remove);

        self.state = live.read(cx).clone();
        self.show_suggestions = *open_st.read(cx);
        self.focus_handle = Some(fh.clone());
        self.on_add = Some(Rc::new(move |tok, w, cx| {
            live_add.update(cx, |s, cx| { s.add_token(tok); cx.notify(); });
            if let Some(cb) = &on_add_ext { cb(tok, w, cx); }
        }));
        self.on_remove = Some(Rc::new(move |tok, w, cx| {
            live_rm.update(cx, |s, cx| { s.remove_token(tok); cx.notify(); });
            if let Some(cb) = &on_rm_ext { cb(tok, w, cx); }
        }));
        let bar = self.render(cx);

        div()
            .id(host_id)
            .on_mouse_down_out(move |_, _, cx| {
                open_out.update(cx, |o, cx| { if *o { *o = false; cx.notify(); } });
            })
            .on_click(move |_, w, cx| {
                fh.focus(w, cx);
                open_st.update(cx, |o, cx| { *o = true; cx.notify(); });
            })
            .on_key_down(move |ev: &KeyDownEvent, w, cx| {
                let mods = ev.keystroke.modifiers;
                if mods.platform || mods.control || mods.alt {
                    return;
                }
                let handled = match ev.keystroke.key.as_str() {
                    "backspace" => {
                        let removed = live_key.update(cx, |s, cx| { let r = s.handle_backspace(); cx.notify(); r });
                        if let Some(tok) = removed && let Some(cb) = &on_rm_k { cb(&tok, w, cx); }
                        true
                    }
                    "enter" => {
                        let added = live_key.update(cx, |s, cx| {
                            let cand = s.matching_suggestions().first().map(|v| (*v).to_string()).unwrap_or_else(|| s.query.clone());
                            let ok = s.add_token(&cand);
                            cx.notify();
                            ok.then_some(cand)
                        });
                        if let Some(tok) = added && let Some(cb) = &on_add_k { cb(&tok, w, cx); }
                        true
                    }
                    "escape" => { open_key.update(cx, |o, cx| { *o = false; cx.notify(); }); true }
                    "down" | "arrowdown" => { open_key.update(cx, |o, cx| { *o = true; cx.notify(); }); true }
                    _ => ev.keystroke.key_char.as_deref()
                        .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
                        .is_some_and(|ch| {
                            live_key.update(cx, |s, cx| { s.query.push_str(ch); cx.notify(); });
                            open_key.update(cx, |o, cx| { if !*o { *o = true; cx.notify(); } });
                            true
                        }),
                };
                if handled { cx.stop_propagation(); }
            })
            .child(bar)
            .into_any_element()
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let t = cx.pajamas();
        let bg = require_token_color(k::CONTROL_BACKGROUND_COLOR_DEFAULT, dark);
        let mut bar = div()
            .id(self.id.clone()).w_full().min_h(px(32.0)).px(px(SpacingScale::S3)).py(px(SpacingScale::S2))
            .rounded(BorderRadius::Lg.px()).border_1().border_color(t.control_border.hsla())
            .bg(bg).flex().flex_wrap().items_center().gap(px(SpacingScale::S2));
        if let Some(fh) = &self.focus_handle {
            bar = bar.track_focus(fh).focus(move |s| s.shadow(FocusRing::shadows(dark)));
        }

        for (idx, token) in self.state.selected.iter().enumerate() {
            let mut pill = GlToken::new(child_id(&self.id, format!("tok-{idx}")), token.clone());
            if let Some(ref cb) = self.on_remove {
                let (cb, name) = (cb.clone(), token.clone());
                pill = pill.on_close(move |_, w, cx| cb(&name, w, cx));
            }
            bar = bar.child(pill.render(cx));
        }

        if self.state.selected.is_empty() && self.state.query.is_empty() {
            bar = bar.child(div().text_size(TypeScale::S300.px()).text_color(t.text_subtle.hsla()).child(self.placeholder));
        } else if !self.state.query.is_empty() {
            bar = bar.child(div().text_size(TypeScale::S300.px()).text_color(t.text_default.hsla()).child(self.state.query.clone()));
        }

        let matches: Vec<String> = if self.show_suggestions {
            self.state.matching_suggestions().into_iter().map(str::to_string).collect()
        } else {
            Vec::new()
        };
        if matches.is_empty() { return bar.into_any_element(); }
        let mut menu = div()
            .w_full().mt(px(SpacingScale::S2)).p(px(SpacingScale::S2))
            .rounded(BorderRadius::Lg.px()).border_1().border_color(t.border_default.hsla())
            .bg(t.bg_overlap.hsla()).flex().flex_col().gap(px(2.0));
        for (ix, item) in matches.into_iter().enumerate() {
            let (cb, val) = (self.on_add.clone(), item.clone());
            menu = menu.child(
                div()
                    .id(child_id(&self.id, format!("sug-{ix}"))).px(px(SpacingScale::S3)).py(px(SpacingScale::S2))
                    .rounded(BorderRadius::Md.px()).cursor_pointer()
                    .text_size(TypeScale::S300.px()).text_color(t.text_default.hsla())
                    .hover(move |s| s.bg(t.bg_subtle.hsla()))
                    .on_click(move |_, w, cx| if let Some(cb) = &cb { cb(&val, w, cx); })
                    .child(item),
            );
        }
        div().flex().flex_col().w_full().child(bar).child(menu).into_any_element()
    }
}
