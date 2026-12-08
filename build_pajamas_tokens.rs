use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde_json::Value;

#[derive(Clone)]
struct LeafToken {
    kind: String,
    raw: String,
    rgba: Option<[u8; 4]>,
    px: Option<f32>,
}

fn is_valid_token_key(key: &str) -> bool {
    !key.is_empty()
        && key.bytes().next().is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && key.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'_')
        })
}

fn parse_hex_color(s: &str) -> Option<[u8; 4]> {
    let hex = s.strip_prefix('#')?;
    match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            Some([r, g, b, 255])
        }
        6 => Some([
            u8::from_str_radix(&hex[0..2], 16).ok()?,
            u8::from_str_radix(&hex[2..4], 16).ok()?,
            u8::from_str_radix(&hex[4..6], 16).ok()?,
            255,
        ]),
        8 => Some([
            u8::from_str_radix(&hex[0..2], 16).ok()?,
            u8::from_str_radix(&hex[2..4], 16).ok()?,
            u8::from_str_radix(&hex[4..6], 16).ok()?,
            u8::from_str_radix(&hex[6..8], 16).ok()?,
        ]),
        _ => None,
    }
}

pub fn parse_css_color(raw: &str) -> Option<[u8; 4]> {
    let s = raw.trim();
    if s.eq_ignore_ascii_case("transparent") {
        return Some([0, 0, 0, 0]);
    }
    if s.starts_with('#') {
        return parse_hex_color(s);
    }
    let inner = s.strip_prefix("rgba(").or_else(|| s.strip_prefix("rgb("))?.strip_suffix(')')?;
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    if parts.len() != 3 && parts.len() != 4 {
        return None;
    }
    let r: u8 = parts[0].parse().ok()?;
    let g: u8 = parts[1].parse().ok()?;
    let b: u8 = parts[2].parse().ok()?;
    let a = if parts.len() == 4 {
        let af: f32 = parts[3].parse().ok()?;
        (af.clamp(0.0, 1.0) * 255.0).round() as u8
    } else {
        255
    };
    Some([r, g, b, a])
}

fn parse_px(raw: &str) -> Option<f32> {
    let s = raw.trim();
    if s == "0" {
        return Some(0.0);
    }
    if let Some(num) = s.strip_suffix("px") {
        return num.trim().parse::<f32>().ok();
    }
    if let Some(num) = s.strip_suffix("rem") {
        return num.trim().parse::<f32>().ok().map(|v| v * 16.0);
    }
    None
}

fn walk_tokens(node: &Value, prefix: &str, out: &mut BTreeMap<String, LeafToken>) {
    let Some(map) = node.as_object() else { return };
    if let Some(val) = map.get("$value").or_else(|| map.get("value")) {
        assert!(is_valid_token_key(prefix), "invalid Pajamas token key: {prefix:?}");
        let kind = map
            .get("$type")
            .or_else(|| map.get("type"))
            .and_then(Value::as_str)
            .unwrap_or("string")
            .to_string();
        let raw = match val {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        assert!(!raw.chars().any(|c| c.is_control()), "control char in token {prefix}");
        let rgba = if kind == "color" {
            Some(parse_css_color(&raw).unwrap_or_else(|| panic!("invalid color token {prefix}: {raw}")))
        } else {
            None
        };
        let px = if kind == "dimension" { parse_px(&raw) } else { None };
        out.insert(prefix.to_string(), LeafToken { kind, raw, rgba, px });
        return;
    }
    for (k, v) in map {
        if k.starts_with('$') {
            continue;
        }
        let next = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
        walk_tokens(v, &next, out);
    }
}

fn kind_enum(kind: &str) -> &'static str {
    match kind {
        "color" => "TokenKind::Color",
        "dimension" => "TokenKind::Dimension",
        "fontFamily" => "TokenKind::FontFamily",
        "fontWeight" => "TokenKind::FontWeight",
        "typography" => "TokenKind::Typography",
        "number" => "TokenKind::Number",
        "shadow" => "TokenKind::Shadow",
        _ => "TokenKind::String",
    }
}

fn fmt_rgba(c: [u8; 4]) -> String {
    format!("Rgba8::new({}, {}, {}, {})", c[0], c[1], c[2], c[3])
}

fn req_color(map: &BTreeMap<String, LeafToken>, key: &str) -> String {
    let tok = map.get(key).unwrap_or_else(|| panic!("missing required token {key}"));
    fmt_rgba(tok.rgba.unwrap_or_else(|| panic!("token {key} is not a color")))
}

fn emit_theme_struct(out: &mut String, const_name: &str, m: &BTreeMap<String, LeafToken>) {
    let fields = [
        ("bg_default", "background.color.default"),
        ("bg_subtle", "background.color.subtle"),
        ("bg_strong", "background.color.strong"),
        ("bg_section", "background.color.section"),
        ("bg_overlap", "background.color.overlap"),
        ("bg_overlay", "background.color.overlay"),
        ("bg_disabled", "background.color.disabled"),
        ("chrome_bg", "application-chrome.background.color"),
        ("text_default", "text.color.default"),
        ("text_strong", "text.color.strong"),
        ("text_subtle", "text.color.subtle"),
        ("text_heading", "text.color.heading"),
        ("text_disabled", "text.color.disabled"),
        ("text_link", "text.color.link"),
        ("text_success", "text.color.success"),
        ("text_warning", "text.color.warning"),
        ("text_danger", "text.color.danger"),
        ("border_default", "border.color.default"),
        ("border_strong", "border.color.strong"),
        ("border_subtle", "border.color.subtle"),
        ("border_section", "border.color.section"),
        ("icon_default", "icon.color.default"),
        ("icon_strong", "icon.color.strong"),
        ("icon_subtle", "icon.color.subtle"),
        ("icon_disabled", "icon.color.disabled"),
        ("icon_info", "icon.color.info"),
        ("icon_success", "icon.color.success"),
        ("icon_warning", "icon.color.warning"),
        ("icon_danger", "icon.color.danger"),
        ("control_border", "control.border.color.default"),
        ("control_border_error", "control.border.color.error"),
        ("focus_ring_outer", "focus-ring.outer.color"),
        ("focus_ring_inner", "focus-ring.inner.color"),
        ("brand_tanuki", "color.brand-orange.02p"),
        ("btn_confirm_bg", "button.confirm.primary.background.color.default"),
        ("btn_confirm_hover", "button.confirm.primary.background.color.hover"),
        ("btn_confirm_active", "button.confirm.primary.background.color.active"),
        ("btn_confirm_fg", "button.confirm.primary.foreground.color.default"),
        ("btn_danger_bg", "button.danger.primary.background.color.default"),
        ("btn_danger_hover", "button.danger.primary.background.color.hover"),
        ("btn_danger_fg", "button.danger.primary.foreground.color.default"),
        ("status_success_bg", "status.success.background.color"),
        ("status_success_icon", "status.success.icon.color"),
        ("status_success_text", "status.success.text.color"),
        ("status_info_bg", "status.info.background.color"),
        ("status_info_icon", "status.info.icon.color"),
        ("status_info_text", "status.info.text.color"),
        ("status_danger_bg", "status.danger.background.color"),
        ("status_danger_icon", "status.danger.icon.color"),
        ("status_danger_text", "status.danger.text.color"),
        ("status_warning_bg", "status.warning.background.color"),
        ("status_warning_icon", "status.warning.icon.color"),
        ("status_warning_text", "status.warning.text.color"),
        ("status_neutral_bg", "status.neutral.background.color"),
        ("status_neutral_icon", "status.neutral.icon.color"),
        ("status_neutral_text", "status.neutral.text.color"),
        ("status_brand_bg", "status.brand.background.color"),
        ("status_brand_icon", "status.brand.icon.color"),
        ("status_brand_text", "status.brand.text.color"),
        ("tab_indicator", "tab.selected.indicator.color.default"),
    ];
    let _ = writeln!(out, "pub const {const_name}: PajamasTokens = PajamasTokens {{");
    for (field, key) in fields {
        let _ = writeln!(out, "    {field}: {},", req_color(m, key));
    }
    let _ = writeln!(out, "}};\n");
}

fn parse_shadow_layers(root: &Value, key: &str) -> Vec<(f32, f32, f32, f32, [u8; 4])> {
    let mut cur = root;
    for seg in key.split('.') {
        cur = cur.get(seg).unwrap_or_else(|| panic!("missing shadow token {key}"));
    }
    let arr = cur.get("$value").and_then(Value::as_array).expect("shadow $value array");
    arr.iter()
        .map(|item| {
            let num = |f: &str| match item.get(f) {
                Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) as f32,
                Some(Value::String(s)) => parse_px(s).unwrap_or(0.0),
                _ => 0.0,
            };
            let color = item
                .get("color")
                .and_then(Value::as_str)
                .and_then(parse_css_color)
                .expect("valid shadow color");
            (num("offsetX"), num("offsetY"), num("blur"), num("spread"), color)
        })
        .collect()
}

fn emit_shadows(out: &mut String, name: &str, layers: &[(f32, f32, f32, f32, [u8; 4])]) {
    let _ = writeln!(out, "pub const {name}: &[ShadowLayer] = &[");
    for (ox, oy, blur, spread, rgba) in layers {
        let _ = writeln!(
            out,
            "    ShadowLayer {{ offset_x: {ox:?}_f32, offset_y: {oy:?}_f32, blur: {blur:?}_f32, spread: {spread:?}_f32, color: {} }},",
            fmt_rgba(*rgba)
        );
    }
    let _ = writeln!(out, "];\n");
}

fn emit_token_keys(out: &mut String, m: &BTreeMap<String, LeafToken>) {
    let _ = writeln!(out, "#[allow(dead_code)]\npub mod token_keys {{");
    for key in m.keys() {
        let ident: String = key
            .bytes()
            .map(|b| if b == b'.' || b == b'-' { '_' } else { (b as char).to_ascii_uppercase() })
            .collect();
        let _ = writeln!(out, "    pub const {ident}: &str = {key:?};");
    }
    let _ = writeln!(out, "}}\n");
}

pub fn generate(out_dir: &Path) {
    let light_json: Value = serde_json::from_str(
        &fs::read_to_string("assets/pajamas/tokens/tokens.json").expect("read light tokens.json"),
    )
    .expect("parse light tokens.json");
    let dark_json: Value = serde_json::from_str(
        &fs::read_to_string("assets/pajamas/tokens/tokens.dark.json").expect("read dark tokens.json"),
    )
    .expect("parse dark tokens.json");

    let mut light_map = BTreeMap::new();
    let mut dark_map = BTreeMap::new();
    walk_tokens(&light_json, "", &mut light_map);
    walk_tokens(&dark_json, "", &mut dark_map);
    assert!(light_map.len() >= 1100, "expected >=1100 light tokens");
    assert_eq!(light_map.len(), dark_map.len(), "light/dark token count mismatch");

    let mut out = String::with_capacity(256 * 1024);
    let _ = writeln!(out, "// @generated by build_pajamas_tokens.rs — do not edit.\n");
    let _ = writeln!(out, "pub const LIGHT_TOKEN_COUNT: usize = {};", light_map.len());
    let _ = writeln!(out, "pub const DARK_TOKEN_COUNT: usize = {};\n", dark_map.len());

    emit_theme_struct(&mut out, "PAJAMAS_LIGHT", &light_map);
    emit_theme_struct(&mut out, "PAJAMAS_DARK", &dark_map);
    emit_token_keys(&mut out, &light_map);

    for (name, key) in [("SM", "shadow.sm"), ("MD", "shadow.md"), ("LG", "shadow.lg")] {
        emit_shadows(&mut out, &format!("SHADOW_{name}_LIGHT"), &parse_shadow_layers(&light_json, key));
        emit_shadows(&mut out, &format!("SHADOW_{name}_DARK"), &parse_shadow_layers(&dark_json, key));
    }

    let mut spacing: Vec<(&str, f32)> = light_map
        .iter()
        .filter_map(|(k, v)| k.strip_prefix("spacing-scale.").zip(v.px))
        .collect();
    spacing.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(b.0)));
    let _ = writeln!(out, "pub const SPACING_SCALE_STEPS: &[(&str, f32)] = &[");
    for (step, px) in spacing {
        let _ = writeln!(out, "    ({step:?}, {px:?}_f32),");
    }
    let _ = writeln!(out, "];\n");

    let mut zlayers: Vec<(&str, i32)> = light_map
        .iter()
        .filter_map(|(k, v)| k.strip_prefix("zindex.").and_then(|s| v.raw.parse::<i32>().ok().map(|n| (s, n))))
        .collect();
    zlayers.sort_by_key(|(_, n)| *n);
    let _ = writeln!(out, "pub const ZINDEX_LAYERS: &[(&str, i32)] = &[");
    for (label, n) in zlayers {
        let _ = writeln!(out, "    ({label:?}, {n}),");
    }
    let _ = writeln!(out, "];\n");

    let _ = writeln!(out, "pub const ALL_TOKENS: &[RawTokenEntry] = &[");
    for (key, lt) in &light_map {
        let dt = dark_map.get(key).unwrap_or_else(|| panic!("missing dark token {key}"));
        let l_rgba = lt.rgba.map_or_else(|| "None".to_string(), |c| format!("Some({})", fmt_rgba(c)));
        let d_rgba = dt.rgba.map_or_else(|| "None".to_string(), |c| format!("Some({})", fmt_rgba(c)));
        let l_px = lt.px.map_or_else(|| "None".to_string(), |v| format!("Some({v:?}_f32)"));
        let d_px = dt.px.map_or_else(|| "None".to_string(), |v| format!("Some({v:?}_f32)"));
        let _ = writeln!(
            out,
            "    RawTokenEntry {{ key: {key:?}, kind: {}, light_raw: {:?}, dark_raw: {:?}, light_rgba: {l_rgba}, dark_rgba: {d_rgba}, light_px: {l_px}, dark_px: {d_px} }},",
            kind_enum(&lt.kind),
            lt.raw,
            dt.raw
        );
    }
    let _ = writeln!(out, "];");
    fs::write(out_dir.join("pajamas_tokens.rs"), out).expect("write pajamas_tokens.rs");
}
