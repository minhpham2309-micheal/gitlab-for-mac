//! Pajamas `GlToken` and `GlTokenSelector` multi-token field state & view.

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{
    require_token_color, token_keys, ActivePajamasTokens as _,
};

/// Official Pajamas token variants (`Default`, `SearchType`, `SearchValue`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GlTokenVariant {
    #[default]
    Default,
    SearchType,
    SearchValue,
}

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Single removable Pajamas token pill (`GlToken`).
#[derive(Clone)]
pub struct GlToken {
    id: ElementId,
    label: SharedString,
    variant: GlTokenVariant,
    icon: Option<SharedString>,
    view_only: bool,
    on_close: Option<ClickCb>,
}

impl GlToken {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            variant: GlTokenVariant::Default,
            icon: None,
            view_only: false,
            on_close: None,
        }
    }

    pub fn variant(mut self, v: GlTokenVariant) -> Self { self.variant = v; self }
    pub fn icon(mut self, icon: impl Into<SharedString>) -> Self { self.icon = Some(icon.into()); self }
    pub fn view_only(mut self, view_only: bool) -> Self { self.view_only = view_only; self }
    pub fn on_close(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(f));
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let fg = require_token_color(token_keys::TOKEN_FOREGROUND_COLOR, dark);
        let bg_key = match self.variant {
            GlTokenVariant::Default => token_keys::TOKEN_BACKGROUND_COLOR,
            GlTokenVariant::SearchType => token_keys::FILTERED_SEARCH_TOKEN_TYPE_BACKGROUND_COLOR_DEFAULT,
            GlTokenVariant::SearchValue => token_keys::FILTERED_SEARCH_TOKEN_DATA_BACKGROUND_COLOR_DEFAULT,
        };
        let bg = require_token_color(bg_key, dark);

        let mut el = div()
            .id(self.id.clone()).h(px(22.0)).px(px(SpacingScale::S2_5)).rounded(BorderRadius::Md.px())
            .bg(bg).text_color(fg).text_size(TypeScale::S100.px()).flex().items_center().gap(px(SpacingScale::S2));

        if let Some(icon) = self.icon {
            el = el.child(GlIcon::new(icon).size(GlIconSize::Px12).color(fg).build(cx));
        }
        el = el.child(self.label);
        if !self.view_only
            && let Some(cb) = self.on_close
        {
            let close_id = ElementId::NamedChild(self.id.into(), "close".into());
            el = el.child(
                div()
                    .id(close_id)
                    .cursor_pointer()
                    .child(GlIcon::new("close-xs").size(GlIconSize::Px12).color(fg).build(cx))
                    .on_click(move |ev, w, cx| cb(ev, w, cx)),
            );
        }
        el.into_any_element()
    }
}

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
        if val.is_empty() || self.selected.contains(&val) {
            return false;
        }
        self.selected.push(val);
        self.query.clear();
        true
    }

    pub fn remove_token(&mut self, token: &str) -> bool {
        if let Some(pos) = self.selected.iter().position(|t| t == token) {
            self.selected.remove(pos);
            true
        } else {
            false
        }
    }

    /// Keyboard Backspace handler: deletes last char of query, or removes last token when empty.
    pub fn handle_backspace(&mut self) -> Option<String> {
        if !self.query.is_empty() {
            self.query.pop();
            None
        } else {
            self.selected.pop()
        }
    }

    pub fn matching_suggestions(&self) -> Vec<&str> {
        let q = self.query.trim().to_ascii_lowercase();
        self.suggestions
            .iter()
            .filter(|s| !self.selected.contains(s))
            .filter(|s| q.is_empty() || s.to_ascii_lowercase().contains(&q))
            .map(String::as_str)
            .collect()
    }
}

type RemoveCb = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Pajamas multi-token input bar (`GlTokenSelector`).
#[derive(Clone)]
pub struct GlTokenSelector {
    id: ElementId,
    state: GlTokenSelectorState,
    placeholder: SharedString,
    on_remove: Option<RemoveCb>,
}

impl GlTokenSelector {
    pub fn new(id: impl Into<ElementId>, state: GlTokenSelectorState) -> Self {
        Self {
            id: id.into(),
            state,
            placeholder: SharedString::from("Select tokens..."),
            on_remove: None,
        }
    }

    pub fn placeholder(mut self, text: impl Into<SharedString>) -> Self {
        self.placeholder = text.into();
        self
    }

    pub fn on_remove(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let mut bar = div()
            .id(self.id.clone()).w_full().min_h(px(32.0)).px(px(SpacingScale::S3)).py(px(SpacingScale::S2))
            .rounded(BorderRadius::Md.px()).border_1().border_color(t.control_border.hsla())
            .bg(t.bg_default.hsla()).flex().flex_wrap().items_center().gap(px(SpacingScale::S2));

        for (idx, token) in self.state.selected.iter().enumerate() {
            let tid = ElementId::NamedChild(self.id.clone().into(), format!("tok-{idx}").into());
            let mut pill = GlToken::new(tid, token.clone());
            if let Some(ref cb) = self.on_remove {
                let cb = cb.clone();
                let name = token.clone();
                pill = pill.on_close(move |_, w, cx| cb(&name, w, cx));
            }
            bar = bar.child(pill.render(cx));
        }

        if self.state.selected.is_empty() && self.state.query.is_empty() {
            bar = bar.child(div().text_size(TypeScale::S300.px()).text_color(t.text_subtle.hsla()).child(self.placeholder));
        } else if !self.state.query.is_empty() {
            bar = bar.child(div().text_size(TypeScale::S300.px()).text_color(t.text_default.hsla()).child(self.state.query));
        }
        bar.into_any_element()
    }
}
