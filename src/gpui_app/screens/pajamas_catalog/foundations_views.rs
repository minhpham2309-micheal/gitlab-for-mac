//! Foundations catalog sections: Token Inspector (1,120 tokens), Color & Data-Viz ramps,
//! Typography/Spacing/Elevation, 511 Icons, 253 Light/Dark Illustrations, 188 File Icons & 124 Logos.

use gpui_kit::{
    div, px, AnyElement, App, IntoElement as _, ParentElement as _, Styled as _,
};

use crate::gpui_app::pajamas::charts::{DataVizHue, DataVizPalette, DATA_VIZ_STEPS};
use crate::gpui_app::pajamas::foundations::{
    all_file_icon_names, all_icon_names, all_illustration_names, all_logo_entries, BorderRadius,
    FontWeightToken, GlFileIcon, GlIcon, GlIconSize, GlIllustration, GlIllustrationSize, GlLogo,
    GlLogoVariant, ShadowLevel, SpacingScale, TypeScale, ALL_ERROR_ILLUSTRATIONS,
};
use crate::gpui_app::pajamas::tokens::{PajamasTokens, ALL_TOKENS};

/// Searchable Token Inspector over all 1,120 compiled Light/Dark Pajamas tokens.
pub fn render_tokens_section(query: &str, dark: bool, _cx: &App) -> AnyElement {
    let t = PajamasTokens::for_mode(dark);
    let q = query.trim().to_ascii_lowercase();
    let matches: Vec<_> = ALL_TOKENS
        .iter()
        .filter(|e| q.is_empty() || e.key.to_ascii_lowercase().contains(&q) || e.raw(dark).to_ascii_lowercase().contains(&q))
        .collect();
    let shown = matches.len().min(60);

    let mut list = div().flex().flex_col().gap(px(4.0))
        .child(div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla())
            .child(format!("Showing {shown} of {} matching tokens ({} total compiled)", matches.len(), ALL_TOKENS.len())));

    for entry in matches.into_iter().take(60) {
        let swatch = if let Some(col) = entry.color(dark) {
            div().size(px(18.0)).rounded(BorderRadius::Sm.px()).bg(col).border_1().border_color(t.border_default.hsla())
        } else {
            div().size(px(18.0)).rounded(BorderRadius::Sm.px()).bg(t.bg_subtle.hsla()).border_1().border_color(t.border_subtle.hsla())
        };
        list = list.child(
            div().w_full().px(px(SpacingScale::S3)).py(px(6.0)).rounded(BorderRadius::Md.px())
                .border_1().border_color(t.border_subtle.hsla()).bg(t.bg_default.hsla())
                .flex().items_center().justify_between().gap(px(SpacingScale::S3))
                .child(div().flex().items_center().gap(px(SpacingScale::S2)).child(swatch)
                    .child(div().font_family("GitLab Mono").text_size(TypeScale::S100.px()).text_color(t.text_default.hsla()).child(entry.key)))
                .child(div().font_family("GitLab Mono").text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(entry.raw(dark))),
        );
    }
    list.into_any_element()
}

/// Color scales, 55-token Data-Viz ramps, Typography `100..800`, Spacing & Elevation gallery.
pub fn render_colors_and_type_section(dark: bool, _cx: &App) -> AnyElement {
    let t = PajamasTokens::for_mode(dark);
    let mut ramps = div().flex().flex_col().gap(px(SpacingScale::S2))
        .child(div().text_size(TypeScale::S400.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child("Data Visualization Palette (55 tokens)"));
    for hue in [DataVizHue::Blue, DataVizHue::Orange, DataVizHue::Aqua, DataVizHue::Green, DataVizHue::Magenta] {
        let mut row = div().flex().items_center().gap(px(4.0))
            .child(div().w(px(72.0)).text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(hue.slug()));
        for step in DATA_VIZ_STEPS {
            row = row.child(div().w(px(28.0)).h(px(20.0)).rounded(BorderRadius::Sm.px()).bg(DataVizPalette::step(hue, step, dark)));
        }
        ramps = ramps.child(row);
    }

    let scales = [
        ("S800 (28px)", TypeScale::S800), ("S700 (24px)", TypeScale::S700), ("S600 (21px)", TypeScale::S600),
        ("S500 (18px)", TypeScale::S500), ("S400 (16px)", TypeScale::S400), ("S300 (14px)", TypeScale::S300),
        ("S200 (13px)", TypeScale::S200), ("S100 (12px)", TypeScale::S100),
    ];
    let mut typo = div().flex().flex_col().gap(px(SpacingScale::S2))
        .child(div().text_size(TypeScale::S400.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child("Typography Scale (GitLab Sans & Mono)"));
    for (lbl, sc) in scales {
        typo = typo.child(div().text_size(sc.px()).text_color(t.text_default.hsla()).child(format!("{lbl} — Pajamas Design System")));
    }

    let mut elev = div().flex().items_center().gap(px(SpacingScale::S4));
    for (lbl, sh) in [("Shadow Sm", ShadowLevel::Sm), ("Shadow Md", ShadowLevel::Md), ("Shadow Lg", ShadowLevel::Lg)] {
        elev = elev.child(div().p(px(SpacingScale::S4)).rounded(BorderRadius::Lg.px()).bg(t.bg_overlap.hsla())
            .border_1().border_color(t.border_subtle.hsla()).shadow(sh.box_shadows(dark))
            .text_size(TypeScale::S200.px()).text_color(t.text_default.hsla()).child(lbl));
    }
    div().flex().flex_col().gap(px(SpacingScale::S5)).child(ramps).child(typo).child(elev).into_any_element()
}

/// Searchable 511 monochrome Pajamas icons gallery.
pub fn render_icons_section(query: &str, dark: bool, cx: &App) -> AnyElement {
    let t = PajamasTokens::for_mode(dark);
    let q = query.trim().to_ascii_lowercase();
    let all = all_icon_names();
    let matches: Vec<_> = all.iter().copied().filter(|n| q.is_empty() || n.contains(&q)).collect();
    let mut grid = div().flex().flex_wrap().gap(px(SpacingScale::S2));
    for name in matches.iter().take(72) {
        grid = grid.child(
            div().w(px(124.0)).p(px(SpacingScale::S2)).rounded(BorderRadius::Md.px())
                .border_1().border_color(t.border_subtle.hsla()).bg(t.bg_default.hsla())
                .flex().flex_col().items_center().gap(px(4.0))
                .child(GlIcon::new(*name).size(GlIconSize::Px16).color(t.icon_default.hsla()).build(cx))
                .child(div().w_full().truncate().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(*name)),
        );
    }
    div().flex().flex_col().gap(px(SpacingScale::S3))
        .child(div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child(format!("Showing {} of {} matching icons ({} bundled)", matches.len().min(72), matches.len(), all.len())))
        .child(grid).into_any_element()
}

/// Searchable 253 Light & Dark multi-color illustrations gallery.
pub fn render_illustrations_section(query: &str, dark: bool, _cx: &App) -> AnyElement {
    let t = PajamasTokens::for_mode(dark);
    let q = query.trim().to_ascii_lowercase();
    let all = all_illustration_names();
    let matches: Vec<_> = all.iter().copied().filter(|n| q.is_empty() || n.contains(&q)).collect();
    let tile = |name: &'static str| {
        div().w(px(164.0)).p(px(SpacingScale::S3)).rounded(BorderRadius::Lg.px())
            .border_1().border_color(t.border_subtle.hsla()).bg(t.bg_default.hsla())
            .flex().flex_col().items_center().gap(px(SpacingScale::S2))
            .child(GlIllustration::new(name).size(GlIllustrationSize::Sm).build_for_mode(dark))
            .child(div().w_full().truncate().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(name))
    };
    let mut err_grid = div().flex().flex_wrap().gap(px(SpacingScale::S3));
    for &name in ALL_ERROR_ILLUSTRATIONS { err_grid = err_grid.child(tile(name)); }
    let mut grid = div().flex().flex_wrap().gap(px(SpacingScale::S3));
    for name in matches.iter().take(24) { grid = grid.child(tile(name)); }
    let mut root = div().flex().flex_col().gap(px(SpacingScale::S4));
    if q.is_empty() {
        root = root
            .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child("HTTP Error Illustrations (403–503)"))
            .child(err_grid);
    }
    root.child(div().text_size(TypeScale::S200.px()).text_color(t.text_subtle.hsla()).child(format!("Showing {} of {} illustrations ({} Light + {} Dark)", matches.len().min(24), matches.len(), all.len(), all.len())))
        .child(grid).into_any_element()
}

/// Searchable 188 multi-color File Icons and 124 Brand/Ecosystem Logos.
pub fn render_logos_and_files_section(query: &str, dark: bool, _cx: &App) -> AnyElement {
    let t = PajamasTokens::for_mode(dark);
    let q = query.trim().to_ascii_lowercase();
    let mut brand_row = div().flex().items_center().gap(px(SpacingScale::S4))
        .child(GlLogo::gitlab().size(36.0).with_clearspace().build_for_mode(dark))
        .child(GlLogo::gitlab().variant(GlLogoVariant::Monochrome).size(36.0).with_clearspace().build_for_mode(dark));
    for (short, _) in all_logo_entries().iter().filter(|(s, _)| q.is_empty() || s.contains(&q)).take(14) {
        brand_row = brand_row.child(
            div().p(px(6.0)).rounded(BorderRadius::Md.px()).border_1().border_color(t.border_subtle.hsla())
                .flex().flex_col().items_center().gap(px(2.0))
                .child(GlLogo::named(short).size(24.0).build_for_mode(dark))
                .child(div().text_size(TypeScale::S100.px()).text_color(t.text_subtle.hsla()).child(*short)),
        );
    }
    let mut files = div().flex().flex_wrap().gap(px(SpacingScale::S2));
    for name in all_file_icon_names().iter().copied().filter(|n| q.is_empty() || n.contains(&q)).take(48) {
        files = files.child(
            div().w(px(110.0)).px(px(6.0)).py(px(4.0)).rounded(BorderRadius::Sm.px())
                .border_1().border_color(t.border_subtle.hsla()).flex().items_center().gap(px(6.0))
                .child(GlFileIcon::by_id(name).size(16.0).build())
                .child(div().truncate().text_size(TypeScale::S100.px()).text_color(t.text_default.hsla()).child(name)),
        );
    }
    div().flex().flex_col().gap(px(SpacingScale::S4))
        .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child(format!("Logos ({} bundled)", all_logo_entries().len())))
        .child(brand_row)
        .child(div().text_size(TypeScale::S300.px()).font_weight(FontWeightToken::Semibold.weight()).text_color(t.text_heading.hsla()).child(format!("File Icons ({} bundled)", all_file_icon_names().len())))
        .child(files).into_any_element()
}
