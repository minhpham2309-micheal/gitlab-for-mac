#!/usr/bin/env python3
"""Download, sanitize, pin, and verify official GitLab Pajamas assets.

Python 3.9+ stdlib-only. Never writes under vendor/ (forbidden by repo hygiene).
Use `--verify` in CI and local checks for offline integrity & hygiene auditing.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import io
import json
import os
import posixpath
import re
import shutil
import ssl
import sys
import tarfile
import urllib.request
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
ASSETS_DIR = REPO_ROOT / "assets" / "pajamas"
MANIFEST_PATH = ASSETS_DIR / "manifest.json"
FONTS_DIR = REPO_ROOT / "fonts"
VENDOR_DIR = REPO_ROOT / "vendor"

# Out-of-band pinned integrity metadata (never TOFU).
PINNED_PACKAGES = {
    "@gitlab/ui": {
        "version": "143.2.0",
        "license": "MIT",
        "tarball": "https://registry.npmjs.org/@gitlab/ui/-/ui-143.2.0.tgz",
        "integrity": (
            "sha512-OahzUCv8vzJ2A5gkb1so0VEMNytMolQQVYV456B+"
            "ie6y4EYrCuiK2U7/H75pnTJ1RK6SqleyNv4RSTZdseeoUw=="
        ),
    },
    "@gitlab/svgs": {
        "version": "3.175.0",
        "license": "MIT",
        "tarball": "https://registry.npmjs.org/@gitlab/svgs/-/svgs-3.175.0.tgz",
        "integrity": (
            "sha512-65yify+JAXH9m84t0dWxoujCtojfks+XRa2jzLkkeHVmrXXD"
            "So0jdhD+OZkekvRqCgQJJ0Cg/qdgPZ5HRilUkQ=="
        ),
    },
    "@gitlab/fonts": {
        "version": "1.3.1",
        "license": "OFL-1.1",
        "tarball": "https://registry.npmjs.org/@gitlab/fonts/-/fonts-1.3.1.tgz",
        "integrity": (
            "sha512-/7Q5Sy9Q3pmutV/1EgURm3iDZtV0HcE4nTwFpHLCrGDdxQ3p"
            "Nv6SdujzeJExnfiI5Y+1FGfOvKwOlmiVuyDtzA=="
        ),
    },
}

PINNED_NAV = {
    "repo": "gitlab-org/gitlab-services/design.gitlab.com",
    "license": "MIT",
    "commit": "70894ef580541b6068ae078efb19417e65773c9f",
    "url": (
        "https://gitlab.com/gitlab-org/gitlab-services/design.gitlab.com/"
        "-/raw/70894ef580541b6068ae078efb19417e65773c9f/nav.json"
    ),
    "sha256": "f371ffbe01926a68bf3ad5e57d6893acf4ed5658dcf88dff63ff4c022a11ac94",
}

REQUIRED_FONT_FILES = [
    "gitlab-sans/GitLabSans-Regular.ttf",
    "gitlab-sans/GitLabSans-Medium.ttf",
    "gitlab-sans/GitLabSans-SemiBold.ttf",
    "gitlab-sans/GitLabSans-Bold.ttf",
    "gitlab-sans/GitLabSans-Italic.ttf",
    "gitlab-mono/GitLabMono-Regular.ttf",
    "gitlab-mono/GitLabMono-Medium.ttf",
    "gitlab-mono/GitLabMono-SemiBold.ttf",
    "gitlab-mono/GitLabMono-Bold.ttf",
    "gitlab-mono/GitLabMono-Italic.ttf",
]

SVG_FORBIDDEN_PATTERNS = [
    ("script tag", re.compile(r"<script\b", re.IGNORECASE)),
    ("XML entity", re.compile(r"<!ENTITY\b", re.IGNORECASE)),
    ("inline event handler", re.compile(r"\bon[a-z]+\s*=", re.IGNORECASE)),
    (
        "external href",
        re.compile(r"""(?:xlink:)?href\s*=\s*["'](?:https?|file):""", re.IGNORECASE),
    ),
]

# Matches host-local user paths without embedding a literal flagged path token.
LOCAL_PATH_RE = re.compile(
    r"(/(?:[Uu]sers|[Hh]ome)/[^/\s\"']+|"
    r"[A-Za-z]:[/\\][Uu]sers[/\\][^/\\\s\"']+)"
)


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def verify_sri_sha512(data: bytes, expected_sri: str, label: str) -> None:
    if not expected_sri.startswith("sha512-"):
        raise ValueError(f"{label}: expected sha512 SRI integrity string")
    digest_b64 = base64.b64encode(hashlib.sha512(data).digest()).decode("ascii")
    actual = f"sha512-{digest_b64}"
    if actual != expected_sri:
        raise ValueError(
            f"{label}: SHA-512 mismatch (expected {expected_sri}, got {actual})"
        )


def fetch_https(url: str) -> bytes:
    if not url.startswith("https://"):
        raise ValueError(f"Refusing non-HTTPS URL: {url}")
    ctx = ssl.create_default_context()
    ctx.minimum_version = ssl.TLSVersion.TLSv1_2
    req = urllib.request.Request(
        url, headers={"User-Agent": "gitlab-for-mac-pajamas-sync/1.0"}
    )
    with urllib.request.urlopen(req, context=ctx, timeout=90) as resp:
        if resp.status != 200:
            raise RuntimeError(f"HTTP {resp.status} fetching {url}")
        return resp.read()


def validate_tar_member(member: tarfile.TarInfo) -> str:
    if (
        member.issym()
        or member.islnk()
        or member.isdev()
        or member.ischr()
        or member.isblk()
        or member.isfifo()
    ):
        raise ValueError(f"Disallowed tar entry type: {member.name}")
    name = member.name.replace("\\", "/")
    if name.startswith("/") or "\x00" in name:
        raise ValueError(f"Unsafe tar path: {member.name}")
    parts = [p for p in name.split("/") if p not in ("", ".")]
    if ".." in parts:
        raise ValueError(f"Path traversal in tar entry: {member.name}")
    return "/".join(parts)


def validate_text_hygiene(rel_path: str, raw: bytes, is_svg: bool) -> None:
    try:
        text = raw.decode("utf-8")
    except UnicodeDecodeError as exc:
        raise ValueError(f"{rel_path}: invalid UTF-8 ({exc})") from exc

    if LOCAL_PATH_RE.search(text):
        raise ValueError(f"{rel_path}: contains disallowed local filesystem path")

    if is_svg:
        if "<svg" not in text.lower():
            raise ValueError(f"{rel_path}: missing <svg root element")
        for label, pattern in SVG_FORBIDDEN_PATTERNS:
            if pattern.search(text):
                raise ValueError(f"{rel_path}: forbidden SVG construct ({label})")


def parse_file_icon_map(js_source: str) -> dict[str, dict[str, str]]:
    result: dict[str, dict[str, str]] = {}
    targets = (
        "fileNameIcons",
        "fileExtensionIcons",
        "twoFileExtensionIcons",
        "threeFileExtensionIcons",
    )
    pair_re = re.compile(
        r"""(?:['"]([^'"]+)['"]|([A-Za-z0-9_$-]+))\s*:\s*['"]([^'"]+)['"]"""
    )
    for var_name in targets:
        match = re.search(
            rf"const\s+{re.escape(var_name)}\s*=\s*\{{(.*?)\}};",
            js_source,
            re.DOTALL,
        )
        if not match:
            raise ValueError(f"file_icon_map.js missing expected map: {var_name}")
        mapping: dict[str, str] = {}
        for quoted_k, bare_k, val in pair_re.findall(match.group(1)):
            key = (quoted_k or bare_k).lower()
            mapping[key] = val
        result[var_name] = dict(sorted(mapping.items()))
    return result


def count_token_leaves(node: object) -> int:
    if isinstance(node, dict):
        if "$value" in node or "value" in node:
            return 1
        return sum(
            count_token_leaves(v) for k, v in node.items() if not k.startswith("$")
        )
    return 0


def audit_bundled_fonts() -> dict[str, dict[str, object]]:
    font_meta: dict[str, dict[str, object]] = {}
    for rel in REQUIRED_FONT_FILES:
        path = FONTS_DIR / rel
        if not path.is_file() or path.is_symlink():
            raise ValueError(f"Missing or invalid static font file: fonts/{rel}")
        raw = path.read_bytes()
        if len(raw) <= 1024 or raw[:4] not in (b"\x00\x01\x00\x00", b"OTTO", b"true"):
            raise ValueError(f"fonts/{rel}: not a valid uncompressed SFNT TrueType file")
        font_meta[f"fonts/{rel}"] = {"sha256": sha256_hex(raw), "bytes": len(raw)}
    return font_meta


def validate_png_bytes(rel_path: str, raw: bytes) -> None:
    if len(raw) < 24 or not raw.startswith(b"\x89PNG\r\n\x1a\n"):
        raise ValueError(f"{rel_path}: invalid PNG header")


def write_asset(rel_path: str, raw: bytes, is_svg: bool) -> None:
    if rel_path.endswith(".png"):
        validate_png_bytes(rel_path, raw)
    else:
        validate_text_hygiene(rel_path, raw, is_svg=is_svg)
    dest = ASSETS_DIR / rel_path
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(raw)


def sync_resources() -> None:
    if VENDOR_DIR.exists():
        raise RuntimeError("Forbidden vendor/ directory exists; aborting.")

    ui_meta = PINNED_PACKAGES["@gitlab/ui"]
    svgs_meta = PINNED_PACKAGES["@gitlab/svgs"]

    print(f"Fetching @gitlab/ui@{ui_meta['version']}...")
    ui_bytes = fetch_https(ui_meta["tarball"])
    verify_sri_sha512(ui_bytes, ui_meta["integrity"], "@gitlab/ui")

    print(f"Fetching @gitlab/svgs@{svgs_meta['version']}...")
    svgs_bytes = fetch_https(svgs_meta["tarball"])
    verify_sri_sha512(svgs_bytes, svgs_meta["integrity"], "@gitlab/svgs")

    print(f"Fetching pinned design.gitlab.com nav.json ({PINNED_NAV['commit'][:8]})...")
    nav_bytes = fetch_https(PINNED_NAV["url"])
    if sha256_hex(nav_bytes) != PINNED_NAV["sha256"]:
        raise ValueError("nav.json SHA-256 mismatch against pinned commit")
    json.loads(nav_bytes.decode("utf-8"))

    if ASSETS_DIR.exists():
        shutil.rmtree(ASSETS_DIR)
    ASSETS_DIR.mkdir(parents=True, exist_ok=True)

    write_asset("nav.json", nav_bytes, is_svg=False)

    light_count = 0
    dark_count = 0
    with tarfile.open(fileobj=io.BytesIO(ui_bytes), mode="r:gz") as tf:
        for member in tf.getmembers():
            norm = validate_tar_member(member)
            if not member.isfile():
                continue
            if norm == "package/src/tokens/build/json/tokens.json":
                raw = tf.extractfile(member).read()
                light_count = count_token_leaves(json.loads(raw.decode("utf-8")))
                write_asset("tokens/tokens.json", raw, is_svg=False)
            elif norm == "package/src/tokens/build/json/tokens.dark.json":
                raw = tf.extractfile(member).read()
                dark_count = count_token_leaves(json.loads(raw.decode("utf-8")))
                write_asset("tokens/tokens.dark.json", raw, is_svg=False)

    if light_count < 1100 or dark_count < 1100:
        raise ValueError(
            f"Unexpected token count (light={light_count}, dark={dark_count})"
        )

    icon_count = 0
    illustration_count = 0
    file_icon_count = 0
    logo_count = 0
    file_icon_map_js = ""

    with tarfile.open(fileobj=io.BytesIO(svgs_bytes), mode="r:gz") as tf:
        for member in tf.getmembers():
            norm = validate_tar_member(member)
            if not member.isfile():
                continue
            if norm.startswith("package/dist/sprite_icons/") and norm.endswith(".svg"):
                name = posixpath.basename(norm)
                write_asset(f"icons/{name}", tf.extractfile(member).read(), is_svg=True)
                icon_count += 1
            elif norm.startswith("package/dist/illustrations/") and norm.endswith(".svg"):
                rel = norm[len("package/dist/illustrations/") :]
                write_asset(
                    f"illustrations/{rel}", tf.extractfile(member).read(), is_svg=True
                )
                illustration_count += 1
            elif norm.startswith("package/dist/illustrations/third-party-logos/") and norm.endswith(
                ".png"
            ):
                rel = norm[len("package/dist/illustrations/") :]
                write_asset(f"logos/{rel}", tf.extractfile(member).read(), is_svg=False)
            elif norm.startswith("package/dist/file_icons/file_icons/") and norm.endswith(
                ".svg"
            ):
                name = posixpath.basename(norm)
                write_asset(
                    f"file_icons/{name}", tf.extractfile(member).read(), is_svg=True
                )
                file_icon_count += 1
            elif norm == "package/dist/logos.json":
                raw = tf.extractfile(member).read()
                logos_doc = json.loads(raw.decode("utf-8"))
                logo_count = len(logos_doc.get("logos", []))
                write_asset("logos/logos.json", raw, is_svg=False)
            elif norm == "package/src/file_icon_map.js":
                file_icon_map_js = tf.extractfile(member).read().decode("utf-8")

    if not file_icon_map_js:
        raise ValueError("Missing package/src/file_icon_map.js in @gitlab/svgs")
    parsed_map = parse_file_icon_map(file_icon_map_js)
    map_bytes = (json.dumps(parsed_map, indent=2, sort_keys=True) + "\n").encode("utf-8")
    write_asset("file_icons/file_icon_map.json", map_bytes, is_svg=False)

    font_meta = audit_bundled_fonts()

    files_index: dict[str, dict[str, object]] = {}
    for root, dirs, filenames in os.walk(ASSETS_DIR):
        dirs.sort()
        for fname in sorted(filenames):
            full = Path(root) / fname
            if full == MANIFEST_PATH:
                continue
            if full.is_symlink():
                raise ValueError(f"Disallowed symlink: {full}")
            rel = full.relative_to(ASSETS_DIR).as_posix()
            raw = full.read_bytes()
            files_index[rel] = {"sha256": sha256_hex(raw), "bytes": len(raw)}

    manifest = {
        "schemaVersion": 1,
        "packages": PINNED_PACKAGES,
        "nav": PINNED_NAV,
        "counts": {
            "tokens_light": light_count,
            "tokens_dark": dark_count,
            "icons": icon_count,
            "illustrations": illustration_count,
            "file_icons": file_icon_count,
            "logos": logo_count,
            "fonts": len(font_meta),
        },
        "fonts": font_meta,
        "files": files_index,
    }
    MANIFEST_PATH.write_text(
        json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    print(
        f"Synced Pajamas assets: {light_count}/{dark_count} tokens, "
        f"{icon_count} icons, {illustration_count} illustrations, "
        f"{file_icon_count} file icons, {logo_count} logos, {len(font_meta)} fonts."
    )


def verify_resources() -> int:
    errors: list[str] = []
    if VENDOR_DIR.exists():
        errors.append("Forbidden vendor/ directory exists.")
    if not MANIFEST_PATH.is_file() or MANIFEST_PATH.is_symlink():
        print("ERROR: assets/pajamas/manifest.json missing.", file=sys.stderr)
        return 1

    manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))
    if manifest.get("packages") != PINNED_PACKAGES:
        errors.append("manifest.json packages/integrity pins do not match sync script.")
    if manifest.get("nav") != PINNED_NAV:
        errors.append("manifest.json nav.json pin does not match sync script.")

    for name, meta in PINNED_PACKAGES.items():
        if name == "@gitlab/fonts" and meta.get("license") != "OFL-1.1":
            errors.append(f"{name}: expected OFL-1.1 license")
        elif name != "@gitlab/fonts" and meta.get("license") != "MIT":
            errors.append(f"{name}: expected MIT license")

    try:
        actual_fonts = audit_bundled_fonts()
        if manifest.get("fonts") != actual_fonts:
            errors.append("manifest.json static font checksums do not match fonts/.")
    except ValueError as exc:
        errors.append(str(exc))

    expected_files: dict[str, dict[str, object]] = manifest.get("files", {})
    actual_rel_paths: set[str] = set()
    for root, dirs, filenames in os.walk(ASSETS_DIR):
        dirs.sort()
        for fname in sorted(filenames):
            full = Path(root) / fname
            if full == MANIFEST_PATH:
                continue
            if full.is_symlink():
                errors.append(f"Disallowed symlink under assets/pajamas: {full}")
                continue
            rel = full.relative_to(ASSETS_DIR).as_posix()
            actual_rel_paths.add(rel)
            if rel not in expected_files:
                errors.append(f"Untracked extra file in assets/pajamas: {rel}")
                continue
            raw = full.read_bytes()
            exp = expected_files[rel]
            if len(raw) != exp.get("bytes") or sha256_hex(raw) != exp.get("sha256"):
                errors.append(f"Checksum/size mismatch: assets/pajamas/{rel}")
            try:
                if rel.endswith(".png"):
                    validate_png_bytes(rel, raw)
                else:
                    validate_text_hygiene(rel, raw, is_svg=rel.endswith(".svg"))
            except ValueError as exc:
                errors.append(str(exc))

    for rel in sorted(set(expected_files) - actual_rel_paths):
        errors.append(f"Missing manifest file: assets/pajamas/{rel}")

    counts = manifest.get("counts", {})
    if counts.get("icons", 0) != 511:
        errors.append(f"Expected 511 sprite icons, got {counts.get('icons')}")
    if counts.get("illustrations", 0) != 253:
        errors.append(f"Expected 253 illustrations, got {counts.get('illustrations')}")
    if counts.get("tokens_light", 0) < 1100 or counts.get("tokens_dark", 0) < 1100:
        errors.append(f"Unexpected token counts: {counts}")

    if errors:
        for err in errors:
            print(f"ERROR: {err}", file=sys.stderr)
        return 1

    print(
        f"Pajamas resource verification passed: {len(actual_rel_paths)} files, "
        f"{counts['tokens_light']}/{counts['tokens_dark']} tokens, "
        f"{counts['icons']} icons, {counts['illustrations']} illustrations, "
        f"{counts['file_icons']} file icons, {counts['logos']} logos, "
        f"{counts['fonts']} static fonts."
    )
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--verify",
        action="store_true",
        help="Offline verify assets/pajamas/ against manifest.json and pinned hashes.",
    )
    args = parser.parse_args()
    if args.verify:
        return verify_resources()
    sync_resources()
    return verify_resources()


if __name__ == "__main__":
    raise SystemExit(main())
