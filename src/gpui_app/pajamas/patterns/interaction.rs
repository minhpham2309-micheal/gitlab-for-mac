//! Interaction patterns: Affordance, `DragDropList` (with keyboard `Alt+Up/Down`),
//! hardened `ObfuscatedSecretField`, `FeatureHotspot`, `FeatureStageBadge`, and `KeyboardShortcutsModal`.

use std::{fmt, rc::Rc};

use gpui_kit::{
    component::kbd::Kbd,
    div, px, AnyElement, App, ClickEvent, ElementId, InteractiveElement as _, IntoElement as _,
    KeyDownEvent, ParentElement as _, SharedString, Styled as _, Window,
};

use crate::gpui_app::pajamas::components::{
    GlBadge, GlBadgeVariant, GlButton, GlButtonCategory, GlButtonSize, GlClipboardButton, GlModal,
    GlModalSize, GlPopover, GlToggle,
};
use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::motion::MotionContext;
use crate::gpui_app::pajamas::tokens::ActivePajamasTokens as _;

/// Pajamas interactive affordance visual tiers (`design.gitlab.com/patterns/affordance`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AffordanceStyle { InteractiveCard, SelectableRow, DragHandle, SubtleTrigger }

/// Reorder `items[from]` to index `to`, returning the new index if moved.
pub fn reorder_item<T>(items: &mut Vec<T>, from: usize, to: usize) -> Option<usize> {
    if from >= items.len() || to >= items.len() || from == to { return None; }
    let item = items.remove(from); items.insert(to, item); Some(to)
}

/// Accessible keyboard fallback (`Alt+Up` / `Alt+Down`) for [`DragDropList`].
pub fn handle_keyboard_reorder<T>(items: &mut Vec<T>, index: usize, move_up: bool) -> Option<usize> {
    if move_up { index.checked_sub(1).and_then(|to| reorder_item(items, index, to)) }
    else { reorder_item(items, index, index + 1) }
}

type ReorderCb = Rc<dyn Fn(usize, usize, &mut Window, &mut App)>;

/// Reorderable list with drag-handle affordance, insertion indicator, and `Alt+Up/Down` fallback.
pub struct DragDropList { id: ElementId, items: Vec<SharedString>, active_drop_index: Option<usize>, on_reorder: Option<ReorderCb> }
impl DragDropList {
    pub fn new(id: impl Into<ElementId>, items: Vec<SharedString>) -> Self { Self { id: id.into(), items, active_drop_index: None, on_reorder: None } }
    pub fn active_drop_index(mut self, ix: Option<usize>) -> Self { self.active_drop_index = ix; self }
    pub fn on_reorder(mut self, f: impl Fn(usize, usize, &mut Window, &mut App) + 'static) -> Self { self.on_reorder = Some(Rc::new(f)); self }
    pub fn render(self, cx: &App) -> AnyElement {
        let (t, len) = (cx.pajamas(), self.items.len());
        let mut col = div().id(self.id.clone()).flex().flex_col().gap(px(SpacingScale::S2));
        for (ix, label) in self.items.into_iter().enumerate() {
            if self.active_drop_index == Some(ix) {
                col = col.child(div().w_full().h(px(2.0)).rounded(BorderRadius::Full.px()).bg(t.btn_confirm_bg.hsla()));
            }
            let rid = ElementId::NamedChild(self.id.clone().into(), format!("dd-{ix}").into());
            let mut row = div().id(rid).flex().items_center().gap(px(SpacingScale::S2))
                .px(px(SpacingScale::S3)).py(px(SpacingScale::S2)).rounded(BorderRadius::Md.px())
                .border_1().border_color(t.border_subtle.hsla()).bg(t.bg_default.hsla()).cursor_grab().hover(|s| s.bg(t.bg_subtle.hsla()))
                .child(GlIcon::new("grip").size(GlIconSize::Px14).color(t.icon_subtle.hsla()).build(cx))
                .child(div().flex_1().text_size(TypeScale::S200.px()).text_color(t.text_default.hsla()).child(label));
            if let Some(cb) = self.on_reorder.clone() {
                row = row.on_key_down(move |ev: &KeyDownEvent, w, cx| {
                    if ev.keystroke.modifiers.alt && ev.keystroke.key == "up" && ix > 0 { cb(ix, ix - 1, w, cx); }
                    else if ev.keystroke.modifiers.alt && ev.keystroke.key == "down" && ix + 1 < len { cb(ix, ix + 1, w, cx); }
                });
            }
            col = col.child(row);
        }
        col.into_any_element()
    }
}

/// Hardened secret state whose `fmt::Debug` NEVER prints the raw value (`[REDACTED]`).
#[derive(Clone)]
pub struct ObfuscatedSecretState { secret: String, revealed: bool, pub auto_remask_secs: u64 }

impl fmt::Debug for ObfuscatedSecretState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ObfuscatedSecretState").field("revealed", &self.revealed)
            .field("auto_remask_secs", &self.auto_remask_secs).field("value", &"[REDACTED]").finish()
    }
}

impl ObfuscatedSecretState {
    pub const DEFAULT_REMASK_SECS: u64 = 30;
    pub fn new(secret: impl Into<String>) -> Self { Self { secret: secret.into(), revealed: false, auto_remask_secs: Self::DEFAULT_REMASK_SECS } }
    pub fn is_revealed(&self) -> bool { self.revealed }
    pub fn toggle(&mut self) { self.revealed = !self.revealed; }
    pub fn on_window_blur(&mut self) { self.revealed = false; }
    pub fn on_host_changed(&mut self) { self.revealed = false; }
    pub fn tick_elapsed(&mut self, elapsed_secs: u64) { if self.revealed && elapsed_secs >= self.auto_remask_secs { self.revealed = false; } }
    pub fn display_value(&self) -> &str { if self.revealed { &self.secret } else { "••••••••••••" } }
    pub fn raw_for_clipboard(&self) -> &str { &self.secret }
}

type ToggleCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Hardened Pajamas obfuscation pattern (`••••••••`, Show/Hide toggle, auto-remask & clipboard notice).
pub struct ObfuscatedSecretField {
    id: ElementId, label: SharedString, state: ObfuscatedSecretState, allow_copy: bool, on_toggle: Option<ToggleCb>,
}

impl ObfuscatedSecretField {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, state: ObfuscatedSecretState) -> Self { Self { id: id.into(), label: label.into(), state, allow_copy: true, on_toggle: None } }
    pub fn allow_copy(mut self, allow: bool) -> Self { self.allow_copy = allow; self }
    pub fn on_toggle(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self { self.on_toggle = Some(Rc::new(f)); self }
    pub fn render(self, cx: &App) -> AnyElement {
        let t = cx.pajamas();
        let mut eye = GlButton::new(ElementId::NamedChild(self.id.clone().into(), "eye".into()))
            .icon(if self.state.is_revealed() { "eye-slash" } else { "eye" }).category(GlButtonCategory::Tertiary).size(GlButtonSize::Small);
        if let Some(cb) = self.on_toggle { eye = eye.on_click(move |ev, w, cx| cb(ev, w, cx)); }
        let mut row = div().flex().items_center().gap(px(SpacingScale::S2)).px(px(SpacingScale::S3)).py(px(SpacingScale::S2))
            .rounded(BorderRadius::Md.px()).border_1().border_color(t.control_border.hsla()).bg(t.bg_subtle.hsla())
            .child(div().flex_1().font_family("GitLab Mono").text_size(TypeScale::S200.px()).text_color(t.text_default.hsla()).child(self.state.display_value().to_string()))
            .child(eye.render(cx));
        if self.allow_copy {
            row = row.child(GlClipboardButton::new(ElementId::NamedChild(self.id.clone().into(), "cp".into()), self.state.raw_for_clipboard().to_string()).render(cx));
        }
        div().flex().flex_col().gap(px(4.0))
            .child(div().text_size(TypeScale::S200.px()).font_weight(FontWeightToken::Medium.weight()).text_color(t.text_heading.hsla()).child(self.label))
            .child(row)
            .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(format!("Auto-masks after {}s or window blur; verify clipboard after pasting.", self.state.auto_remask_secs)))
            .into_any_element()
    }
}
/// Feature discovery pulsing dot (`static` under Reduce Motion) paired with dismissible `GlPopover`.
pub struct FeatureHotspot { id: ElementId, title: SharedString, body: SharedString, motion_ctx: MotionContext }
impl FeatureHotspot {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, body: impl Into<SharedString>) -> Self { Self { id: id.into(), title: title.into(), body: body.into(), motion_ctx: MotionContext::system() } }
    pub fn reduce_motion_override(mut self, r: Option<bool>) -> Self { self.motion_ctx = MotionContext::with_override(r); self }
    pub fn render(self, cx: &App) -> AnyElement {
        let (t, reduced, body) = (cx.pajamas(), self.motion_ctx.is_reduced(cx), self.body);
        let dot = div().size(px(10.0)).rounded(BorderRadius::Full.px()).bg(t.status_info_icon.hsla())
            .border_2().border_color(if reduced { t.bg_default.hsla() } else { t.status_info_bg.hsla() });
        GlPopover::new(self.id).title(self.title).show_close_button(true).trigger(dot).content(move |_, _, _| div().child(body.clone())).render(cx)
    }
}

/// Feature lifecycle stage badge (`Experiment` / `Beta` / `Deprecated`) + optional gated toggle row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FeatureStage { Experiment, Beta, Deprecated }

pub struct FeatureStageBadge;
impl FeatureStageBadge {
    pub fn render(id: impl Into<ElementId>, stage: FeatureStage, cx: &App) -> AnyElement {
        let (lbl, var) = match stage {
            FeatureStage::Experiment => ("Experiment", GlBadgeVariant::Tier),
            FeatureStage::Beta => ("Beta", GlBadgeVariant::Info),
            FeatureStage::Deprecated => ("Deprecated", GlBadgeVariant::Warning),
        };
        GlBadge::new(id).label(lbl).variant(var).render(cx)
    }
    pub fn toggle_row(id: impl Into<ElementId>, label: impl Into<SharedString>, stage: FeatureStage, enabled: bool, window: &mut Window, cx: &mut App) -> AnyElement {
        let (base, lbl): (ElementId, SharedString) = (id.into(), label.into());
        div().flex().items_center().justify_between().gap(px(SpacingScale::S3))
            .child(div().flex().items_center().gap(px(SpacingScale::S2)).child(lbl.clone()).child(Self::render(ElementId::NamedChild(base.clone().into(), "stg".into()), stage, cx)))
            .child(GlToggle::new(ElementId::NamedChild(base.into(), "tgl".into()), lbl, enabled).label_position(crate::gpui_app::pajamas::components::GlToggleLabelPosition::Hidden).render(window, cx))
            .into_any_element()
    }
}

/// Keyboard shortcuts cheat-sheet modal (`?`) rendered with `gpui_kit::component::kbd::Kbd`.
#[derive(Debug, Clone)]
pub struct ShortcutGroup { pub title: SharedString, pub entries: Vec<(SharedString, SharedString)> }

fn parse_shortcut_keystroke(spec: &str) -> gpui_kit::Keystroke {
    let mut ks = gpui_kit::Keystroke::default();
    for part in spec.split('-') {
        match part.to_ascii_lowercase().as_str() {
            "cmd" | "super" => ks.modifiers.platform = true,
            "ctrl" | "control" => ks.modifiers.control = true,
            "alt" | "opt" => ks.modifiers.alt = true,
            "shift" => ks.modifiers.shift = true,
            key => ks.key = key.to_string(),
        }
    }
    ks
}
pub struct KeyboardShortcutsModal { groups: Vec<ShortcutGroup> }
impl KeyboardShortcutsModal {
    pub fn new(groups: Vec<ShortcutGroup>) -> Self { Self { groups } }
    pub fn open(self, window: &mut Window, cx: &mut App) {
        let parsed: Vec<(SharedString, Vec<(SharedString, gpui_kit::Keystroke)>)> = self.groups.into_iter()
            .map(|g| (g.title, g.entries.into_iter().map(|(d, k)| (d, parse_shortcut_keystroke(k.as_ref()))).collect())).collect();
        GlModal::new("Keyboard shortcuts").size(GlModalSize::Lg).dismissible(true).body(move |_, cx| {
            let t = cx.pajamas();
            let mut col = div().flex().flex_col().gap(px(SpacingScale::S4));
            for (title, entries) in &parsed {
                let mut sec = div().flex().flex_col().gap(px(SpacingScale::S2))
                    .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child(title.clone()));
                for (desc, ks) in entries {
                    sec = sec.child(div().flex().items_center().justify_between().py(px(2.0)).text_size(TypeScale::S200.px()).child(desc.clone()).child(Kbd::new(ks.clone())));
                }
                col = col.child(sec);
            }
            col.into_any_element()
        }).open(window, cx);
    }
}
