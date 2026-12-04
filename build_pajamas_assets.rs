use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use flate2::write::DeflateEncoder;
use flate2::Compression;
use serde_json::Value;

fn walk_assets(root: &Path, dir: &Path, ext: &str, out: &mut Vec<(String, PathBuf)>) {
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()))
        .map(|r| r.expect("dir entry"))
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            walk_assets(root, &path, ext, out);
        } else if path.extension().and_then(|s| s.to_str()) == Some(ext) {
            println!("cargo:rerun-if-changed={}", path.display());
            let rel = path
                .strip_prefix(root)
                .expect("strip prefix")
                .to_string_lossy()
                .replace('\\', "/");
            out.push((rel, path));
        }
    }
}

fn collect_illustration_vars(node: &Value, prefix: &str, out: &mut BTreeMap<String, String>) {
    let Some(map) = node.as_object() else { return };
    if let Some(val) = map.get("$value").or_else(|| map.get("value")) {
        if prefix.starts_with("illustration.") {
            let css_var = format!("--gl-{}", prefix.replace('.', "-"));
            let raw = match val {
                Value::String(s) => s.trim().to_string(),
                Value::Number(n) => n.to_string(),
                other => panic!("unexpected illustration token value for {prefix}: {other}"),
            };
            assert!(is_safe_css_value(&raw), "unsafe illustration token value {prefix}: {raw:?}");
            out.insert(css_var, raw);
        }
        return;
    }
    for (k, v) in map {
        if k.starts_with('$') {
            continue;
        }
        let next = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
        collect_illustration_vars(v, &next, out);
    }
}

fn is_safe_css_value(v: &str) -> bool {
    if v.is_empty() || v.contains(['<', '>', '"', '\'', ';']) {
        return false;
    }
    if let Some(hex) = v.strip_prefix('#') {
        return matches!(hex.len(), 3 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    if v.starts_with("rgba(") && v.ends_with(')') {
        return v.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'(' | b')' | b',' | b'.' | b' '));
    }
    v.strip_suffix("px").unwrap_or(v).parse::<f32>().is_ok()
}

fn resolve_illustration_vars(svg: &str, vars: &BTreeMap<String, String>, label: &str) -> String {
    let mut result = String::with_capacity(svg.len());
    let mut rest = svg;
    while let Some(idx) = rest.find("var(--gl-illustration-") {
        result.push_str(&rest[..idx]);
        let after = &rest[idx + 4..];
        let close = after.find(')').unwrap_or_else(|| panic!("unclosed var() in {label}"));
        let inside = &after[..close];
        let var_name = inside.split(',').next().unwrap_or("").trim();
        let resolved = vars
            .get(var_name)
            .unwrap_or_else(|| panic!("unresolved CSS variable {var_name} in {label}"));
        result.push_str(resolved);
        rest = &after[close + 1..];
    }
    result.push_str(rest);
    assert!(
        !result.contains("var(--gl-illustration-"),
        "unresolved --gl-illustration variable remained in {label}"
    );
    result
}

fn push_compressed(
    blob: &mut Vec<u8>,
    entries: &mut Vec<(String, usize, usize, usize)>,
    asset_path: String,
    raw: &[u8],
) {
    let offset = blob.len();
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::best());
    enc.write_all(raw).expect("deflate write");
    let compressed = enc.finish().expect("deflate finish");
    let compressed_len = compressed.len();
    blob.extend_from_slice(&compressed);
    entries.push((asset_path, offset, compressed_len, raw.len()));
}

fn emit_str_slice(out: &mut String, name: &str, items: &[String]) {
    let _ = writeln!(out, "pub const {name}: &[&str] = &[");
    for item in items {
        let _ = writeln!(out, "    {item:?},");
    }
    let _ = writeln!(out, "];\n");
}

fn emit_pair_slice(out: &mut String, name: &str, pairs: &[(String, String)]) {
    let _ = writeln!(out, "pub const {name}: &[(&str, &str)] = &[");
    for (k, v) in pairs {
        let _ = writeln!(out, "    ({k:?}, {v:?}),");
    }
    let _ = writeln!(out, "];\n");
}

pub fn generate(out_dir: &Path) {
    let light_json: Value = serde_json::from_str(
        &fs::read_to_string("assets/pajamas/tokens/tokens.json").expect("read light tokens"),
    )
    .expect("parse light tokens");
    let dark_json: Value = serde_json::from_str(
        &fs::read_to_string("assets/pajamas/tokens/tokens.dark.json").expect("read dark tokens"),
    )
    .expect("parse dark tokens");

    let mut light_vars = BTreeMap::new();
    let mut dark_vars = BTreeMap::new();
    collect_illustration_vars(&light_json, "", &mut light_vars);
    collect_illustration_vars(&dark_json, "", &mut dark_vars);

    let mut blob = Vec::with_capacity(1024 * 1024);
    let mut entries: Vec<(String, usize, usize, usize)> = Vec::with_capacity(1250);

    let mut icon_files = Vec::new();
    walk_assets(Path::new("assets/pajamas/icons"), Path::new("assets/pajamas/icons"), "svg", &mut icon_files);
    let mut icon_names = Vec::with_capacity(icon_files.len());
    for (rel, path) in icon_files {
        let raw = fs::read(&path).expect("read icon svg");
        let name = rel.strip_suffix(".svg").expect("svg ext").to_string();
        icon_names.push(name);
        push_compressed(&mut blob, &mut entries, format!("pajamas/icons/{rel}"), &raw);
    }

    let mut illus_files = Vec::new();
    walk_assets(
        Path::new("assets/pajamas/illustrations"),
        Path::new("assets/pajamas/illustrations"),
        "svg",
        &mut illus_files,
    );
    let mut illus_names = Vec::with_capacity(illus_files.len());
    for (rel, path) in illus_files {
        let text = fs::read_to_string(&path).expect("read illustration utf8");
        let name = rel.strip_suffix(".svg").expect("svg ext").to_string();
        illus_names.push(name);
        let light_svg = resolve_illustration_vars(&text, &light_vars, &rel);
        let dark_svg = resolve_illustration_vars(&text, &dark_vars, &rel);
        push_compressed(
            &mut blob,
            &mut entries,
            format!("pajamas/illustrations/light/{rel}"),
            light_svg.as_bytes(),
        );
        push_compressed(
            &mut blob,
            &mut entries,
            format!("pajamas/illustrations/dark/{rel}"),
            dark_svg.as_bytes(),
        );
    }

    let mut file_icon_files = Vec::new();
    walk_assets(
        Path::new("assets/pajamas/file_icons"),
        Path::new("assets/pajamas/file_icons"),
        "svg",
        &mut file_icon_files,
    );
    let mut file_icon_names = Vec::with_capacity(file_icon_files.len());
    for (rel, path) in file_icon_files {
        let raw = fs::read(&path).expect("read file icon svg");
        let name = rel.strip_suffix(".svg").expect("svg ext").to_string();
        file_icon_names.push(name);
        push_compressed(&mut blob, &mut entries, format!("pajamas/file_icons/{rel}"), &raw);
    }

    let mut logo_pngs = Vec::new();
    walk_assets(Path::new("assets/pajamas/logos"), Path::new("assets/pajamas/logos"), "png", &mut logo_pngs);
    for (rel, path) in logo_pngs {
        let raw = fs::read(&path).expect("read logo png");
        push_compressed(&mut blob, &mut entries, format!("pajamas/logos/{rel}"), &raw);
    }

    entries.sort_by(|a, b| a.0.cmp(&b.0));
    icon_names.sort();
    illus_names.sort();
    file_icon_names.sort();

    let logos_path = Path::new("assets/pajamas/logos/logos.json");
    println!("cargo:rerun-if-changed={}", logos_path.display());
    let logos_doc: Value = serde_json::from_str(&fs::read_to_string(logos_path).expect("read logos.json"))
        .expect("parse logos.json");
    let mut logo_entries: Vec<(String, String)> = logos_doc
        .get("logos")
        .and_then(Value::as_array)
        .expect("logos array")
        .iter()
        .filter_map(|item| {
            let full = item.get("name")?.as_str()?;
            let rel = full.strip_prefix("illustrations/")?;
            let (short, target) = if let Some(stem) = rel.strip_suffix(".svg") {
                (stem.rsplit('/').next().unwrap_or(stem), stem.to_string())
            } else {
                let stem = rel.strip_suffix(".png")?;
                (stem.rsplit('/').next().unwrap_or(stem), rel.to_string())
            };
            Some((short.to_string(), target))
        })
        .collect();
    logo_entries.sort();

    let map_path = Path::new("assets/pajamas/file_icons/file_icon_map.json");
    println!("cargo:rerun-if-changed={}", map_path.display());
    let map_doc: Value = serde_json::from_str(&fs::read_to_string(map_path).expect("read file_icon_map.json"))
        .expect("parse file_icon_map.json");
    let extract_map = |key: &str| -> Vec<(String, String)> {
        let mut pairs: Vec<(String, String)> = map_doc
            .get(key)
            .and_then(Value::as_object)
            .unwrap_or_else(|| panic!("missing {key} in file_icon_map.json"))
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().expect("string icon id").to_string()))
            .collect();
        pairs.sort();
        pairs
    };

    fs::write(out_dir.join("pajamas_assets.bin"), &blob).expect("write pajamas_assets.bin");

    let mut out = String::with_capacity(128 * 1024);
    let _ = writeln!(out, "// @generated by build_pajamas_assets.rs — do not edit.\n");
    let _ = writeln!(out, "pub const PAJAMAS_ASSETS_BLOB: &[u8] = include_bytes!(concat!(env!(\"OUT_DIR\"), \"/pajamas_assets.bin\"));\n");
    let _ = writeln!(out, "pub const PAJAMAS_ASSETS_INDEX: &[PajamasAssetEntry] = &[");
    for (path, offset, compressed_len, raw_len) in &entries {
        let _ = writeln!(
            out,
            "    PajamasAssetEntry {{ path: {path:?}, offset: {offset}, compressed_len: {compressed_len}, raw_len: {raw_len} }},"
        );
    }
    let _ = writeln!(out, "];\n");
    emit_str_slice(&mut out, "PAJAMAS_ICON_NAMES", &icon_names);
    emit_str_slice(&mut out, "PAJAMAS_ILLUSTRATION_NAMES", &illus_names);
    emit_str_slice(&mut out, "PAJAMAS_FILE_ICON_NAMES", &file_icon_names);
    emit_pair_slice(&mut out, "PAJAMAS_LOGO_ENTRIES", &logo_entries);
    emit_pair_slice(&mut out, "FILE_NAME_ICONS", &extract_map("fileNameIcons"));
    emit_pair_slice(&mut out, "FILE_EXT_ICONS", &extract_map("fileExtensionIcons"));
    emit_pair_slice(&mut out, "TWO_EXT_ICONS", &extract_map("twoFileExtensionIcons"));
    emit_pair_slice(&mut out, "THREE_EXT_ICONS", &extract_map("threeFileExtensionIcons"));

    fs::write(out_dir.join("pajamas_assets.rs"), out).expect("write pajamas_assets.rs");
}
