//! Pajamas `GlLabel` supporting regular & scoped (`scope::value`) GitLab labels
//! with dynamic WCAG relative-luminance contrast selection.

use std::rc::Rc;

use gpui_kit::{
    div, px, rgb, AnyElement, App, ClickEvent, ElementId, Hsla, InteractiveElement as _,
    IntoElement as _, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window,
};

use crate::gpui_app::pajamas::foundations::{
    BorderRadius, FontWeightToken, GlIcon, GlIconSize, SpacingScale, TypeScale,
};
use crate::gpui_app::pajamas::tokens::{
    require_token_color, token_keys, ActivePajamasTokens as _,
};

/// Parse a GitLab hex label string (`"#1F75CB"` or `"#fff"`) into `(r, g, b)`.
pub fn parse_label_hex(raw: &str) -> (u8, u8, u8) {
    let hex = raw.trim().trim_start_matches('#');
    if !hex.is_ascii() {
        return (0x66, 0x66, 0x66);
    }
    match hex.len() {
        3 => {
            let d = |i| u8::from_str_radix(&hex[i..i + 1], 16).unwrap_or(0x88) * 17;
            (d(0), d(1), d(2))
        }
        6 => {
            let d = |i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0x88);
            (d(0), d(2), d(4))
        }
        _ => (0x66, 0x66, 0x66),
    }
}

fn srgb_channel_lum(c: u8) -> f32 {
    let s = c as f32 / 255.0;
    if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
}

/// Relative luminance in `[0.0, 1.0]` per WCAG 2.1.
pub fn relative_luminance(r: u8, g: u8, b: u8) -> f32 {
    0.2126 * srgb_channel_lum(r) + 0.7152 * srgb_channel_lum(g) + 0.0722 * srgb_channel_lum(b)
}

/// Choose `#FFFFFF` (`label.dark.text.color`) or `#18171D` (`label.light.text.color`) maximizing WCAG contrast.
pub fn contrast_foreground_for_hex(bg_hex: &str) -> u32 {
    let (r, g, b) = parse_label_hex(bg_hex);
    let bg_lum = relative_luminance(r, g, b);
    let white_ratio = (1.0 + 0.05) / (bg_lum + 0.05);
    let dark_lum = relative_luminance(0x18, 0x17, 0x1D);
    let dark_ratio = (bg_lum + 0.05) / (dark_lum + 0.05);
    if white_ratio >= dark_ratio { 0xFFFFFF } else { 0x18171D }
}

/// Split a GitLab scoped label (`"type::bug"`) into `(scope, value)`.
pub fn split_scoped_label(title: &str) -> Option<(&str, &str)> {
    let (scope, val) = title.split_once("::")?;
    if scope.is_empty() || val.is_empty() { None } else { Some((scope, val)) }
}

type ClickCb = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Pajamas GitLab label pill (regular and scoped `key::value`, optional remove `×`).
#[derive(Clone)]
pub struct GlLabel {
    id: ElementId,
    title: SharedString,
    background_hex: SharedString,
    scoped: bool,
    on_remove: Option<ClickCb>,
    on_click: Option<ClickCb>,
}

impl GlLabel {
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        background_hex: impl Into<SharedString>,
    ) -> Self {
        let title = title.into();
        let scoped = split_scoped_label(title.as_ref()).is_some();
        Self {
            id: id.into(),
            title,
            background_hex: background_hex.into(),
            scoped,
            on_remove: None,
            on_click: None,
        }
    }

    pub fn scoped(mut self, scoped: bool) -> Self { self.scoped = scoped; self }
    pub fn on_remove(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }
    pub fn on_click(mut self, f: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }

    pub fn render(self, cx: &App) -> AnyElement {
        let dark = cx.pajamas_is_dark();
        let t = cx.pajamas();
        let (r, g, b) = parse_label_hex(self.background_hex.as_ref());
        let bg_u32 = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
        let bg: Hsla = rgb(bg_u32).into();
        let dark_bg = contrast_foreground_for_hex(self.background_hex.as_ref()) == 0xFFFFFF;
        let fg = require_token_color(
            if dark_bg { token_keys::LABEL_DARK_TEXT_COLOR } else { token_keys::LABEL_LIGHT_TEXT_COLOR },
            dark,
        );
        let scoped_parts = self.scoped.then(|| split_scoped_label(self.title.as_ref())).flatten();
        let rm_icon_key = if scoped_parts.is_some() {
            token_keys::LABEL_SCOPED_BUTTON_ICON_COLOR_DEFAULT
        } else if dark_bg {
            token_keys::LABEL_DARK_BUTTON_ICON_COLOR_DEFAULT
        } else {
            token_keys::LABEL_LIGHT_BUTTON_ICON_COLOR_DEFAULT
        };
        let rm_icon_color = require_token_color(rm_icon_key, dark);

        let remove_btn = self.on_remove.map(|cb| {
            let rm_id = ElementId::NamedChild(self.id.clone().into(), "rm".into());
            div()
                .id(rm_id)
                .pl(px(2.0))
                .cursor_pointer()
                .child(GlIcon::new("close-xs").size(GlIconSize::Px12).color(rm_icon_color).build(cx))
                .on_click(move |ev, w, cx| cb(ev, w, cx))
        });

        let mut pill = div()
            .id(self.id)
            .h(px(20.0))
            .rounded(BorderRadius::Full.px())
            .overflow_hidden()
            .text_size(TypeScale::S100.px())
            .font_weight(FontWeightToken::Medium.weight())
            .flex()
            .items_center();

        if let Some((scope, val)) = scoped_parts {
            let scoped_fg = require_token_color(token_keys::LABEL_SCOPED_TEXT_COLOR, dark);
            pill = pill
                .border_1()
                .border_color(bg)
                .bg(t.bg_default.hsla())
                .child(
                    div()
                        .h_full()
                        .px(px(SpacingScale::S3))
                        .bg(bg)
                        .text_color(fg)
                        .flex()
                        .items_center()
                        .child(scope.to_string()),
                )
                .child(
                    div()
                        .h_full()
                        .px(px(SpacingScale::S3))
                        .text_color(scoped_fg)
                        .flex()
                        .items_center()
                        .gap(px(SpacingScale::S1))
                        .child(val.to_string())
                        .children(remove_btn),
                );
        } else {
            pill = pill
                .px(px(SpacingScale::S3))
                .bg(bg)
                .text_color(fg)
                .gap(px(SpacingScale::S1))
                .child(self.title)
                .children(remove_btn);
        }

        if let Some(cb) = self.on_click {
            pill = pill.cursor_pointer().on_click(move |ev, w, cx| cb(ev, w, cx));
        }
        pill.into_any_element()
    }
}
