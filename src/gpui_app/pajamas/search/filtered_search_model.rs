//! Bounded tokenized query model for Pajamas `GlFilteredSearch`.
//!
//! Enforces `MAX_FILTER_TOKENS = 32` and `MAX_FILTER_QUERY_BYTES = 2048` on all
//! parse/insert operations, and validates each token's operator against `allowed_operators`.

use gpui_kit::SharedString;

use super::filtered_search_suggestions::GlFilteredSearchSuggestion;

pub const MAX_FILTER_TOKENS: usize = 32;
pub const MAX_FILTER_QUERY_BYTES: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilterOperator { Is, IsNot, Or, LessThan, GreaterThan }

impl FilterOperator {
    pub const fn symbol(self) -> &'static str {
        match self { Self::Is => "=", Self::IsNot => "!=", Self::Or => "||", Self::LessThan => "<", Self::GreaterThan => ">" }
    }
    pub fn parse(raw: &str) -> Option<Self> {
        match raw { "=" => Some(Self::Is), "!=" => Some(Self::IsNot), "||" => Some(Self::Or), "<" => Some(Self::LessThan), ">" => Some(Self::GreaterThan), _ => None }
    }
}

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
    pub fn new(key: impl Into<SharedString>, title: impl Into<SharedString>, allowed_operators: &'static [FilterOperator]) -> Self {
        Self { key: key.into(), title: title.into(), icon: None, allowed_operators, unique: false, suggestions: Vec::new() }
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

#[derive(Debug, Clone, Default)]
pub struct GlFilteredSearchState {
    pub specs: Vec<FilterTokenSpec>,
    pub tokens: Vec<GlFilteredSearchTokenData>,
    pub terms: Vec<SharedString>,
    pub draft: String,
    pub suggestions_open: bool,
    pub highlighted_suggestion: usize,
}

impl GlFilteredSearchState {
    pub fn new(specs: Vec<FilterTokenSpec>) -> Self { Self { specs, ..Default::default() } }
    pub fn spec_for(&self, key: &str) -> Option<&FilterTokenSpec> {
        self.specs.iter().find(|s| s.key.as_ref().eq_ignore_ascii_case(key))
    }

    pub fn push_token(&mut self, token: GlFilteredSearchTokenData) -> Result<(), FilterParseError> {
        if self.tokens.len() >= MAX_FILTER_TOKENS {
            return Err(FilterParseError::TooManyTokens { max: MAX_FILTER_TOKENS });
        }
        let Some(spec) = self.spec_for(&token.key) else {
            return Err(FilterParseError::UnknownToken { key: token.key });
        };
        if !spec.allows(token.operator) {
            return Err(FilterParseError::UnsupportedOperator { key: token.key, operator: token.operator });
        }
        if spec.unique && self.tokens.iter().any(|t| t.key.eq_ignore_ascii_case(&token.key)) {
            return Err(FilterParseError::DuplicateUniqueToken { key: token.key });
        }
        self.tokens.push(token);
        Ok(())
    }

    pub fn remove_token(&mut self, index: usize) -> Option<GlFilteredSearchTokenData> {
        if index < self.tokens.len() { Some(self.tokens.remove(index)) } else { None }
    }

    pub fn backspace_on_empty_draft(&mut self) -> bool {
        if !self.draft.is_empty() { return false; }
        if let Some(term) = self.terms.pop() { self.draft = term.to_string(); return true; }
        if let Some(tok) = self.tokens.pop() {
            self.draft = format!("{}{}{}", tok.key, tok.operator.symbol(), tok.value);
            return true;
        }
        false
    }

    pub fn clear(&mut self) {
        self.tokens.clear(); self.terms.clear(); self.draft.clear(); self.suggestions_open = false;
    }

    pub fn parse_query(&mut self, raw: &str) -> Result<(), FilterParseError> {
        if raw.len() > MAX_FILTER_QUERY_BYTES {
            return Err(FilterParseError::QueryTooLong { bytes: raw.len(), max: MAX_FILTER_QUERY_BYTES });
        }
        let mut next = Self::new(self.specs.clone());
        for part in split_query_parts(raw) {
            if let Some((key, op, val)) = split_token_expr(&part) && next.spec_for(key).is_some() {
                next.push_token(GlFilteredSearchTokenData {
                    key: key.to_string().into(), operator: op, value: val.to_string().into(),
                })?;
                continue;
            }
            if !part.is_empty() { next.terms.push(part.into()); }
        }
        self.tokens = next.tokens;
        self.terms = next.terms;
        self.draft.clear();
        Ok(())
    }

    pub fn serialize_query(&self) -> String {
        let mut parts: Vec<String> = self.tokens.iter().map(|t| {
            if t.value.contains(' ') { format!("{}{}\"{}\"", t.key, t.operator.symbol(), t.value) }
            else { format!("{}{}{}", t.key, t.operator.symbol(), t.value) }
        }).collect();
        for term in &self.terms { parts.push(term.to_string()); }
        if !self.draft.trim().is_empty() { parts.push(self.draft.trim().to_string()); }
        parts.join(" ")
    }

    pub fn active_suggestions(&self) -> Vec<GlFilteredSearchSuggestion> {
        let q = self.draft.trim().to_ascii_lowercase();
        if let Some((key, _, val)) = split_token_expr(&self.draft) && let Some(spec) = self.spec_for(key) {
            let vq = val.to_ascii_lowercase();
            return spec.suggestions.iter()
                .filter(|s| vq.is_empty() || s.value.to_ascii_lowercase().contains(&vq) || s.title.to_ascii_lowercase().contains(&vq))
                .cloned().collect();
        }
        self.specs.iter()
            .filter(|s| q.is_empty() || s.key.to_ascii_lowercase().contains(&q) || s.title.to_ascii_lowercase().contains(&q))
            .map(|s| GlFilteredSearchSuggestion::new(format!("{}=", s.key), s.title.clone()).secondary(s.key.clone()))
            .collect()
    }

    /// Apply a picked autocomplete suggestion while preserving `key=` prefixes.
    /// Returns `true` when a complete token was committed and callers should trigger submit.
    pub fn apply_suggestion(&mut self, picked_value: &str) -> bool {
        if picked_value.ends_with('=') {
            self.draft = picked_value.to_string();
            self.suggestions_open = !self.active_suggestions().is_empty();
            return false;
        }
        if let Some((key, op, _)) = split_token_expr(&self.draft)
            && self.spec_for(key).is_some()
        {
            self.draft = format!("{key}{}{picked_value}", op.symbol());
            let raw = self.serialize_query();
            if self.parse_query(&raw).is_ok() {
                self.suggestions_open = false;
                return true;
            }
            return false;
        }
        self.draft = picked_value.to_string();
        self.suggestions_open = false;
        false
    }
}

fn split_token_expr(part: &str) -> Option<(&str, FilterOperator, &str)> {
    for sym in ["!=", "||", "=", "<", ">"] {
        if let Some((k, v)) = part.split_once(sym) && !k.is_empty() {
            return Some((k, FilterOperator::parse(sym)?, v.trim_matches('"')));
        }
    }
    None
}

fn split_query_parts(raw: &str) -> Vec<String> {
    let (mut out, mut cur, mut in_quotes) = (Vec::new(), String::new(), false);
    for ch in raw.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => if !cur.is_empty() { out.push(std::mem::take(&mut cur)); },
            c => cur.push(c),
        }
    }
    if !cur.is_empty() { out.push(cur); }
    out
}
