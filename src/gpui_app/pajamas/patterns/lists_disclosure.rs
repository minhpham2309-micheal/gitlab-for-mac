//! List, disclosure, settings, contextual help, and empty-state Pajamas product patterns.

use std::rc::Rc;

use gpui_kit::{
    div, px, AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{
    GlBadge, GlBadgeVariant, GlButton, GlButtonCategory, GlButtonSize, GlButtonVariant, GlCollapse,
    GlEmptyState, GlEmptyStateMode, GlLink, GlPopover,
};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Inline contextual help icon + `GlPopover` + safe `Learn more` link.
pub struct ContextualHelp { id: ElementId, title: SharedString, body: SharedString, learn_more_href: Option<SharedString> }

impl ContextualHelp {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, body: impl Into<SharedString>) -> Self {
        Self { id: id.into(), title: title.into(), body: body.into(), learn_more_href: None }
    }
    pub fn learn_more_href(mut self, href: impl Into<SharedString>) -> Self { self.learn_more_href = Some(href.into()); self }
    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let (body, href, lid) = (self.body, self.learn_more_href, ElementId::NamedChild(self.id.clone().into(), "more".into()));
        let trigger = GlIcon::new("question-o").size(GlIconSize::Px14).color(t.icon_subtle.hsla()).build(cx);
        GlPopover::new(self.id).title(self.title).show_close_button(true).trigger(trigger).content(move |_, _, cx| {
            let mut col = div().flex().flex_col().gap(px(SpacingScale::S2)).child(body.clone());
            if let Some(url) = &href { col = col.child(GlLink::new(lid.clone(), "Learn more").href(url.clone()).render(cx)); }
            col
        }).render(cx)
    }
}

/// Official Pajamas Empty State presets (`design.gitlab.com/patterns/empty-states`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EmptyStatePreset { FirstTime, NoSearchResults, PermissionDenied, ErrorRetry }

impl EmptyStatePreset {
    pub const ALL: [Self; 4] = [Self::FirstTime, Self::NoSearchResults, Self::PermissionDenied, Self::ErrorRetry];
    pub const fn illustration_name(self) -> &'static str {
        match self {
            Self::FirstTime => "empty-state/empty-projects-md",
            Self::NoSearchResults => "empty-state/empty-search-md",
            Self::PermissionDenied => "status/status-alert-md",
            Self::ErrorRetry => "status/status-fail-md",
        }
    }
    pub fn build(self, id: impl Into<ElementId>, subject: &str, mode: GlEmptyStateMode) -> GlEmptyState {
        let (title, desc) = match self {
            Self::FirstTime => (format!("No {subject} yet"), format!("Create your first {subject} to start tracking work here.")),
            Self::NoSearchResults => (format!("No {subject} match your filters"), "Try adjusting or clearing your search terms and filters.".to_string()),
            Self::PermissionDenied => (format!("You do not have access to {subject}"), "Ask a project maintainer for permission to view this resource.".to_string()),
            Self::ErrorRetry => (format!("Unable to load {subject}"), "Check your connection or instance status and try again.".to_string()),
        };
        GlEmptyState::new(id, title).description(desc).illustration(self.illustration_name()).mode(mode)
    }
}

/// GitLab Embedded CRUD Card (`header + count badge + create form + bordered rows + footer`).
pub struct EmbeddedCrudCard {
    id: ElementId, title: SharedString, count: usize, action_label: Option<SharedString>,
    on_action: Option<ClickCb>, form_open: bool, create_form: Option<AnyElement>,
    rows: Vec<AnyElement>, empty_label: SharedString, footer: Option<AnyElement>,
}

impl EmbeddedCrudCard {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, count: usize) -> Self {
        Self { id: id.into(), title: title.into(), count, action_label: None, on_action: None, form_open: false, create_form: None, rows: Vec::new(), empty_label: "No items yet".into(), footer: None }
    }
    pub fn primary_action(mut self, label: impl Into<SharedString>, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.action_label = Some(label.into()); self.on_action = Some(Rc::new(f)); self
    }
    pub fn create_form(mut self, open: bool, el: impl IntoElement) -> Self { self.form_open = open; self.create_form = Some(el.into_any_element()); self }
    pub fn rows(mut self, rows: Vec<AnyElement>) -> Self { self.rows = rows; self }
    pub fn empty_label(mut self, s: impl Into<SharedString>) -> Self { self.empty_label = s.into(); self }
    pub fn footer(mut self, el: impl IntoElement) -> Self { self.footer = Some(el.into_any_element()); self }

    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let mut hdr = div().flex().items_center().justify_between().px(px(SpacingScale::S4)).py(px(SpacingScale::S3))
            .bg(t.bg_subtle.hsla()).border_b_1().border_color(t.border_subtle.hsla())
            .child(
                div().flex().items_center().gap(px(SpacingScale::S2))
                    .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child(self.title))
                    .child(GlBadge::new(ElementId::NamedChild(self.id.clone().into(), "cnt".into())).label(self.count.to_string()).variant(GlBadgeVariant::Neutral).render(cx)),
            );
        if let Some(lbl) = self.action_label {
            let mut btn = GlButton::new(ElementId::NamedChild(self.id.clone().into(), "act".into())).label(lbl).size(GlButtonSize::Small);
            if let Some(cb) = self.on_action { btn = btn.on_click(move |ev, w, cx| cb(ev, w, cx)); }
            hdr = hdr.child(btn.render(cx));
        }

        let mut card = div().id(self.id.clone()).w_full().rounded(BorderRadius::Lg.px()).border_1()
            .border_color(t.border_default.hsla()).bg(t.bg_default.hsla()).overflow_hidden().child(hdr);
        if let Some(form) = self.create_form {
            let fid = ElementId::NamedChild(self.id.clone().into(), "form".into());
            card = card.child(GlCollapse::new(fid, self.form_open, div().p(px(SpacingScale::S4)).border_b_1().border_color(t.border_subtle.hsla()).child(form)).render(window, cx));
        }
        if self.rows.is_empty() {
            card = card.child(div().p(px(SpacingScale::S5)).text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child(self.empty_label));
        } else {
            let mut list = div().flex().flex_col();
            for (ix, row) in self.rows.into_iter().enumerate() {
                let mut wrap = div().px(px(SpacingScale::S4)).py(px(SpacingScale::S3)).child(row);
                if ix > 0 { wrap = wrap.border_t_1().border_color(t.border_subtle.hsla()); }
                list = list.child(wrap);
            }
            card = card.child(list);
        }
        if let Some(ft) = self.footer {
            card = card.child(div().px(px(SpacingScale::S4)).py(px(SpacingScale::S3)).border_t_1().border_color(t.border_subtle.hsla()).bg(t.bg_subtle.hsla()).child(ft));
        }
        card.into_any_element()
    }
}

/// Progressive disclosure block pairing a concise summary with expandable details.
pub struct ProgressiveDisclosure { id: ElementId, summary: SharedString, expanded: bool, details: AnyElement, on_toggle: Option<ClickCb> }

impl ProgressiveDisclosure {
    pub fn new(id: impl Into<ElementId>, summary: impl Into<SharedString>, expanded: bool, details: impl IntoElement) -> Self {
        Self { id: id.into(), summary: summary.into(), expanded, details: details.into_any_element(), on_toggle: None }
    }
    pub fn on_toggle(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_toggle = Some(Rc::new(f)); self }
    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let mut btn = GlButton::new(ElementId::NamedChild(self.id.clone().into(), "btn".into()))
            .label(if self.expanded { "Hide details" } else { "Show details" })
            .category(GlButtonCategory::Tertiary).variant(GlButtonVariant::Confirm).size(GlButtonSize::Small);
        if let Some(cb) = self.on_toggle { btn = btn.on_click(move |ev, w, cx| cb(ev, w, cx)); }
        div().flex().flex_col().gap(px(SpacingScale::S2))
            .child(div().flex().items_center().justify_between().gap(px(SpacingScale::S2)).child(self.summary).child(btn.render(cx)))
            .child(GlCollapse::new(ElementId::NamedChild(self.id.into(), "col".into()), self.expanded, self.details).render(window, cx))
            .into_any_element()
    }
}

/// Truncated item list with `Show N more` / `Show less` reveal control.
pub struct ShowMoreControl { id: ElementId, visible_limit: usize, expanded: bool, items: Vec<AnyElement>, on_toggle: Option<ClickCb> }

impl ShowMoreControl {
    pub fn new(id: impl Into<ElementId>, visible_limit: usize, expanded: bool, items: Vec<AnyElement>) -> Self {
        Self { id: id.into(), visible_limit: visible_limit.max(1), expanded, items, on_toggle: None }
    }
    pub fn on_toggle(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_toggle = Some(Rc::new(f)); self }
    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let (mut head, mut tail) = (Vec::new(), Vec::new());
        for (ix, el) in self.items.into_iter().enumerate() {
            if ix < self.visible_limit { head.push(el); } else { tail.push(el); }
        }
        let hidden = tail.len();
        let mut col = div().flex().flex_col().gap(px(SpacingScale::S2)).children(head);
        if hidden > 0 {
            col = col.child(GlCollapse::new(ElementId::NamedChild(self.id.clone().into(), "rest".into()), self.expanded, div().flex().flex_col().gap(px(SpacingScale::S2)).children(tail)).render(window, cx));
            let label = if self.expanded { "Show less".to_string() } else { format!("Show {hidden} more") };
            let mut btn = GlButton::new(ElementId::NamedChild(self.id.into(), "more".into())).label(label).category(GlButtonCategory::Tertiary).size(GlButtonSize::Small);
            if let Some(cb) = self.on_toggle { btn = btn.on_click(move |ev, w, cx| cb(ev, w, cx)); }
            col = col.child(div().flex().child(btn.render(cx)));
        }
        col.into_any_element()
    }
}

/// Expandable Pajamas Settings section with dirty-state badge and collapsible body.
pub struct SettingsSection {
    id: ElementId, title: SharedString, description: SharedString,
    expanded: bool, dirty: bool, body: AnyElement, on_toggle: Option<ClickCb>,
}

impl SettingsSection {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, description: impl Into<SharedString>, expanded: bool, body: impl IntoElement) -> Self {
        Self { id: id.into(), title: title.into(), description: description.into(), expanded, dirty: false, body: body.into_any_element(), on_toggle: None }
    }
    pub fn dirty(mut self, d: bool) -> Self { self.dirty = d; self }
    pub fn on_toggle(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_toggle = Some(Rc::new(f)); self }
    pub fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.pajamas();
        let mut btn = GlButton::new(ElementId::NamedChild(self.id.clone().into(), "exp".into()))
            .label(if self.expanded { "Collapse" } else { "Expand" }).category(GlButtonCategory::Secondary).size(GlButtonSize::Small);
        if let Some(cb) = self.on_toggle { btn = btn.on_click(move |ev, w, cx| cb(ev, w, cx)); }
        let mut title_row = div().flex().items_center().gap(px(SpacingScale::S2))
            .child(div().text_size(TypeScale::S500.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child(self.title));
        if self.dirty {
            title_row = title_row.child(GlBadge::new(ElementId::NamedChild(self.id.clone().into(), "dirty".into())).label("Unsaved").variant(GlBadgeVariant::Warning).render(cx));
        }
        div().w_full().py(px(SpacingScale::S4)).border_b_1().border_color(t.border_subtle.hsla()).flex().flex_col().gap(px(SpacingScale::S3))
            .child(div().flex().items_start().justify_between().gap(px(SpacingScale::S4))
                .child(div().flex().flex_col().gap(px(4.0)).child(title_row).child(div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child(self.description)))
                .child(btn.render(cx)))
            .child(GlCollapse::new(ElementId::NamedChild(self.id.into(), "body".into()), self.expanded, self.body).render(window, cx))
            .into_any_element()
    }
}
