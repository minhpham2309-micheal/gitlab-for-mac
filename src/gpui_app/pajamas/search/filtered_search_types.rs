//! Core data types, operator metadata, and tokenizer helpers for `GlFilteredSearch`.

use gpui_kit::SharedString;

use super::filtered_search_suggestions::GlFilteredSearchSuggestion;

pub const MAX_FILTER_TOKENS: usize = 32;
pub const MAX_FILTER_QUERY_BYTES: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilterOperator { Is, IsNot, Or, LessThan, GreaterThan }

impl FilterOperator {
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Is => "=",
            Self::IsNot => "!=",
            Self::Or => "||",
            Self::LessThan => "<",
            Self::GreaterThan => ">",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Is => "is",
            Self::IsNot => "is not",
            Self::Or => "is one of",
            Self::LessThan => "less than",
            Self::GreaterThan => "greater than",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "=" => Some(Self::Is),
            "!=" => Some(Self::IsNot),
            "||" => Some(Self::Or),
            "<" => Some(Self::LessThan),
            ">" => Some(Self::GreaterThan),
            _ => None,
        }
    }
}

/// Outcome of handling a keyboard event on [`super::GlFilteredSearchState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestionKeyOutcome { Ignored, Moved, Advanced, Committed, Dismissed, Submit }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilterParseError {
    QueryTooLong { bytes: usize, max: usize },
    TooManyTokens { max: usize },
    UnsupportedOperator { key: SharedString, operator: FilterOperator },
    UnknownToken { key: SharedString },
    DuplicateUniqueToken { key: SharedString },
}

#[derive(Debug, Clone)]
pub struct FilterTokenSpec {
    pub key: SharedString,
    pub title: SharedString,
    pub icon: Option<SharedString>,
    pub allowed_operators: &'static [FilterOperator],
    pub unique: bool,
    pub suggestions: Vec<GlFilteredSearchSuggestion>,
}

impl FilterTokenSpec {
    pub fn new(
        key: impl Into<SharedString>,
        title: impl Into<SharedString>,
        allowed_operators: &'static [FilterOperator],
    ) -> Self {
        Self {
            key: key.into(),
            title: title.into(),
            icon: None,
            allowed_operators,
            unique: false,
            suggestions: Vec::new(),
        }
    }
    pub fn icon(mut self, ic: impl Into<SharedString>) -> Self { self.icon = Some(ic.into()); self }
    pub fn unique(mut self, u: bool) -> Self { self.unique = u; self }
    pub fn suggestions(mut self, s: Vec<GlFilteredSearchSuggestion>) -> Self { self.suggestions = s; self }
    pub fn allows(&self, op: FilterOperator) -> bool { self.allowed_operators.contains(&op) }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlFilteredSearchTokenData {
    pub key: SharedString,
    pub operator: FilterOperator,
    pub value: SharedString,
}

pub(super) fn split_token_expr(part: &str) -> Option<(&str, FilterOperator, &str)> {
    // Pick the earliest operator occurrence so values containing `!=` (e.g. `label=a!=b`) split at `=`.
    let mut best: Option<(usize, &str)> = None;
    for sym in ["!=", "||", "=", "<", ">"] {
        if let Some(pos) = part.find(sym) && pos > 0 {
            let replace = match best {
                None => true,
                Some((bp, bs)) => pos < bp || (pos == bp && sym.len() > bs.len()),
            };
            if replace { best = Some((pos, sym)); }
        }
    }
    let (pos, sym) = best?;
    let key = &part[..pos];
    let val = part[pos + sym.len()..].trim_matches('"');
    Some((key, FilterOperator::parse(sym)?, val))
}

pub(super) fn split_query_parts(raw: &str) -> Vec<String> {
    let (mut out, mut cur, mut in_quotes) = (Vec::new(), String::new(), false);
    for ch in raw.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}
