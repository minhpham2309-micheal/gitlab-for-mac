#!/usr/bin/env python3
"""Verify 100% design.gitlab.com & Pajamas Design System coverage with zero omissions."""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
MANIFEST_PATH = REPO_ROOT / "assets" / "pajamas" / "manifest.json"
TOKENS_LIGHT_PATH = REPO_ROOT / "assets" / "pajamas" / "tokens" / "tokens.json"
TOKENS_DARK_PATH = REPO_ROOT / "assets" / "pajamas" / "tokens" / "tokens.dark.json"
GPUI_APP_DIR = REPO_ROOT / "src" / "gpui_app"
PAJAMAS_DIR = GPUI_APP_DIR / "pajamas"
CATALOG_DIR = GPUI_APP_DIR / "screens" / "pajamas_catalog"

REQUIRED_PAJAMAS_MODULES = [
    "a11y",
    "animated_icons",
    "charts",
    "components",
    "content",
    "dashboards",
    "directives",
    "dropdowns",
    "forms",
    "foundations",
    "loading",
    "motion",
    "objects",
    "patterns",
    "search",
    "table",
    "tokens",
    "utilities",
]

REQUIRED_SYMBOLS = [
    # Foundations & Motion
    "PajamasTokens", "ActivePajamasTokens", "GlIcon", "GlIllustration", "GlFileIcon", "GlLogo",
    "TypeScale", "SpacingScale", "BorderRadius", "ShadowLevel", "DurationToken", "PajamasEasing",
    "MotionContext", "GlLoadingIcon", "GlSkeletonLoader", "GlDashboardSkeleton", "GlProgressBar",
    # 13 Animated Icons
    "GlAnimatedChevronRightDownIcon", "GlAnimatedChevronLgRightDownIcon",
    "GlAnimatedChevronDownUpIcon", "GlAnimatedChevronLgDownUpIcon",
    "GlAnimatedStarIcon", "GlAnimatedTodoIcon", "GlAnimatedNotificationIcon",
    "GlAnimatedSidebarIcon", "GlAnimatedSortIcon", "GlAnimatedSmileIcon",
    "GlAnimatedUploadIcon", "GlAnimatedLoaderIcon", "GlAnimatedDuoChatIcon",
    # Core, Messaging, Overlays, Nav
    "GlButton", "GlButtonGroup", "GlSorting", "GlClipboardButton", "GlBadge", "GlExperimentBadge",
    "GlLabel", "GlLink", "GlAvatar", "GlAvatarsInline", "GlToken", "GlTokenSelector",
    "GlSegmentedControl", "GlToggle", "GlColorModeToggle", "GlAlert", "GlBanner",
    "GlBroadcastMessage", "GlToast", "push_gl_toast", "GlCard", "GlAttributeList", "GlCollapse",
    "GlAccordion", "GlEmptyState", "GlMarkdown", "GlBreadcrumb", "GlNavItem", "GlTabs",
    "GlScrollableTabs", "GlPagination", "GlKeysetPagination", "GlPath", "GlTree", "GlModal",
    "GlDrawer", "GlTooltip", "GlPopover",
    # Dropdowns, Search, 16 Form Elements, Tables, Utilities, Directives
    "GlBaseDropdown", "GlDisclosureDropdown", "GlCollapsibleListbox", "GlMenuDropdown",
    "GlSearchBoxByType", "GlSearchBoxByClick", "GlFilteredSearch",
    "GlFormInput", "GlFormTextarea", "GlFormPasswordInput", "GlFormCharacterCount",
    "GlFormCheckbox", "GlFormCheckboxGroup", "GlFormRadio", "GlFormRadioGroup",
    "GlFormSelect", "GlFormCombobox", "GlFormGroup", "GlFormInputGroup", "GlInputGroupText",
    "GlFormFields", "GlDatepicker", "GlDaterangePicker", "GlFormDate", "GlMultiStepFormTemplate",
    "GlTableLite", "GlTable", "GlInfiniteScroll", "GlAnimatedNumber", "GlFriendlyWrap",
    "GlIntersectionObserver", "GlIntersperse", "GlSprintf", "GlTruncate", "GlTruncateText",
    "GlConfetti", "HoverLoadExt", "OutsideClickExt", "ResizeObserverExt", "SafeHtml",
    "SafeLinkExt", "WithGlTooltipExt", "WithGlModalTriggerExt",
    # Charts (13) & Dashboards
    "DataVizPalette", "GlChart", "GlChartLegend", "GlChartTooltip", "GlLineChart", "GlAreaChart",
    "GlSparklineChart", "GlBarChart", "GlColumnChart", "GlStackedColumnChart",
    "GlDiscreteScatterChart", "GlHeatmap", "GlGaugeChart", "GlSingleStat", "GlMiniPipelineGraph",
    "GlDashboardPanel", "GlDashboardLayout",
    # Patterns (29/29) & Duo UI Kit
    "MessagingPattern", "DestructiveConfirmModal", "SaveFeedbackBar", "LoadingOrchestrator",
    "ContextualHelp", "EmptyStatePreset", "EmbeddedCrudCard", "ProgressiveDisclosure",
    "ShowMoreControl", "SettingsSection", "DragDropList", "ObfuscatedSecretField",
    "FeatureHotspot", "FeatureStageBadge", "KeyboardShortcutsModal", "MrReportWidget",
    "GlGraphCanvas", "DuoCtaButton", "DuoSlashCommandMenu", "DuoFeedbackBar", "DuoChatPanel",
    "DuoAiDisclaimerBanner", "DuoFlowCard", "SuperSidebarPattern", "FormPageShell",
    "FilterBarPattern", "SearchHeaderPattern", "DashboardPattern", "NotificationRoutingPolicy",
    # Objects (3/3), Content (4/4), Accessibility (10/10)
    "GlObjectHeader", "GlJobRow", "GlJobObjectCard", "GlMergeRequestHeader", "GlMergeRequestCard",
    "format_relative", "format_absolute_date", "format_tooltip_utc", "format_duration",
    "to_sentence_case", "pluralize", "oxford_list", "wcag_contrast_ratio", "audit_pajamas_tokens",
    "FocusReturnHandle", "RovingFocusGroup", "SkipLink", "PajamasA11yExt", "sr_only",
]


def _flatten_tokens(node: object, prefix: str = "", out: dict[str, str] | None = None) -> dict[str, str]:
    if out is None:
        out = {}
    if isinstance(node, dict):
        if "$value" in node or "value" in node:
            if prefix:
                out[prefix] = str(node.get("$type", node.get("type", "string")))
            return out
        for k, v in node.items():
            if k.startswith("$"):
                continue
            _flatten_tokens(v, f"{prefix}.{k}" if prefix else k, out)
    return out


def _check_zero_phantom_tokens(errors: list[str]) -> None:
    if not TOKENS_LIGHT_PATH.is_file() or not TOKENS_DARK_PATH.is_file():
        errors.append("Missing Pajamas token JSON files under assets/pajamas/tokens/")
        return
    light = _flatten_tokens(json.loads(TOKENS_LIGHT_PATH.read_text(encoding="utf-8")))
    dark = _flatten_tokens(json.loads(TOKENS_DARK_PATH.read_text(encoding="utf-8")))
    if set(light) != set(dark):
        errors.append(f"Light/Dark token key set drift: {len(light)} vs {len(dark)}")
    valid_keys = set(light) & set(dark)
    color_keys = {k for k in valid_keys if light[k] == "color" and dark[k] == "color"}
    prefixes = sorted({k.split(".")[0] for k in valid_keys})
    color_call_pat = re.compile(
        r'\b(?:token_color|pajamas_color|token_rgba|require_token_color|require_token_rgba|tk|tok)\s*\(\s*"([^"]+)"'
    )
    any_call_pat = re.compile(r'\blookup_token\s*\(\s*"([^"]+)"')
    lit_pat = re.compile(r'"((?:' + "|".join(re.escape(p) for p in prefixes) + r')\.[a-z0-9._-]+)"')
    for rs in sorted(GPUI_APP_DIR.rglob("*.rs")):
        rel = rs.relative_to(REPO_ROOT)
        lines = [line.split("//", 1)[0] for line in rs.read_text(encoding="utf-8").splitlines()]
        code = "\n".join(lines)
        for m in color_call_pat.finditer(code):
            key = m.group(1)
            lineno = code.count("\n", 0, m.start()) + 1
            if key not in valid_keys:
                errors.append(f"Phantom Pajamas token key {key!r} at {rel}:{lineno}")
            elif key not in color_keys:
                errors.append(f"Non-color Pajamas token key {key!r} passed to color lookup at {rel}:{lineno}")
        for pat in (any_call_pat, lit_pat):
            for m in pat.finditer(code):
                key = m.group(1)
                if key not in valid_keys:
                    lineno = code.count("\n", 0, m.start()) + 1
                    errors.append(f"Phantom Pajamas token key {key!r} at {rel}:{lineno}")


def main() -> int:
    errors: list[str] = []
    _check_zero_phantom_tokens(errors)

    if not MANIFEST_PATH.is_file():
        errors.append(f"Missing manifest: {MANIFEST_PATH}")
        manifest = {}
    else:
        manifest = json.loads(MANIFEST_PATH.read_text(encoding="utf-8"))

    counts = manifest.get("counts", {})
    expected_counts = {
        "tokens_light": 1120,
        "tokens_dark": 1120,
        "icons": 511,
        "illustrations": 253,
        "file_icons": 188,
        "logos": 124,
        "fonts": 10,
    }
    for key, minimum in expected_counts.items():
        actual = counts.get(key, 0)
        if actual < minimum:
            errors.append(f"Manifest count '{key}'={actual} < expected {minimum}")

    mod_rs = (PAJAMAS_DIR / "mod.rs").read_text(encoding="utf-8")
    for mod in REQUIRED_PAJAMAS_MODULES:
        if f"pub mod {mod};" not in mod_rs:
            errors.append(f"Missing pub mod {mod} in src/gpui_app/pajamas/mod.rs")

    corpus = "\n".join(
        p.read_text(encoding="utf-8")
        for p in sorted(PAJAMAS_DIR.rglob("*.rs")) + sorted(CATALOG_DIR.rglob("*.rs"))
    )
    missing_syms = [
        sym for sym in REQUIRED_SYMBOLS
        if not re.search(rf"\b{re.escape(sym)}\b", corpus)
    ]
    if missing_syms:
        errors.append(f"Missing Pajamas symbols ({len(missing_syms)}): {', '.join(missing_syms)}")

    if "GlSocks" not in corpus:
        errors.append("Missing GlSocks April Fools easter egg in Pajamas Catalog")

    notices = REPO_ROOT / "THIRD_PARTY_NOTICES.md"
    if not notices.is_file():
        errors.append("Missing THIRD_PARTY_NOTICES.md")
    else:
        txt = notices.read_text(encoding="utf-8")
        for token in ["@gitlab/ui", "@gitlab/svgs", "@gitlab/fonts", "MIT", "OFL-1.1", "SIL OPEN FONT LICENSE"]:
            if token not in txt:
                errors.append(f"THIRD_PARTY_NOTICES.md missing required license attribution: {token}")

    if errors:
        for err in errors:
            print(f"ERROR: {err}", file=sys.stderr)
        return 1

    print(
        f"Pajamas 100% coverage audit passed: "
        f"{len(REQUIRED_PAJAMAS_MODULES)}/{len(REQUIRED_PAJAMAS_MODULES)} modules, "
        f"{len(REQUIRED_SYMBOLS)}/{len(REQUIRED_SYMBOLS)} symbols, "
        f"{counts.get('tokens_light')}/{counts.get('tokens_dark')} Light/Dark tokens, "
        f"{counts.get('icons')} icons, {counts.get('illustrations')}x2 illustrations, "
        f"{counts.get('file_icons')} file icons, {counts.get('logos')} logos, "
        f"{counts.get('fonts')} static fonts, THIRD_PARTY_NOTICES.md (MIT + OFL-1.1)."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
