#!/usr/bin/env bash
set -euo pipefail

# Extracts the changelog section for a SemVer version from CHANGELOG.md.
# Supports Keep a Changelog headings ("## [0.2.0] - YYYY-MM-DD") and "## v0.2.0" headings.

version="${1:-}"
changelog_path="${2:-CHANGELOG.md}"

if [[ -z "$version" || ! -f "$changelog_path" ]]; then
  exit 0
fi

clean_version="${version#v}"
base_version="${clean_version%%-*}"
base_version="${base_version%%+*}"

extract_for() {
  local ver="$1"
  awk -v bracket="## [${ver}]" -v vpref="## v${ver}" '
    function matches_heading(line, prefix, next_ch) {
      if (index(line, prefix) != 1) return 0
      if (length(line) == length(prefix)) return 1
      next_ch = substr(line, length(prefix) + 1, 1)
      return (next_ch == " " || next_ch == "\t")
    }
    !found && (matches_heading($0, bracket) || matches_heading($0, vpref)) {
      found = 1
      next
    }
    found && (/^## / || /^\[[^]]+\]:[[:space:]]+https?:\/\//) { exit }
    found && !started && NF == 0 { next }
    found { started = 1; print }
  ' "$changelog_path"
}

section=$(extract_for "$clean_version")
if [[ -z "$section" && "$base_version" != "$clean_version" ]]; then
  section=$(extract_for "$base_version")
fi

if [[ -n "$section" ]]; then
  printf '%s\n' "$section" | awk '
    NF { last = NR }
    { lines[NR] = $0 }
    END { for (i = 1; i <= last; i++) print lines[i] }
  '
fi
