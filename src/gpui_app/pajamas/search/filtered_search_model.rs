//! Bounded tokenized query state for Pajamas `GlFilteredSearch` with 3-step
//! Key → Operator (`=`, `!=`, `||`, `<`, `>`) → Value autocomplete and keyboard navigation.

use gpui_kit::SharedString;

use super::filtered_search_suggestions::GlFilteredSearchSuggestion;
use super::filtered_search_types::{split_query_parts, split_token_expr};

pub use super::filtered_search_types::{
    FilterOperator, FilterParseError, FilterTokenSpec, GlFilteredSearchTokenData,
    SuggestionKeyOutcome, MAX_FILTER_QUERY_BYTES, MAX_FILTER_TOKENS,
};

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
            self.draft = if tok.value.chars().any(char::is_whitespace) {
                format!("{}{}\"{}\"", tok.key, tok.operator.symbol(), tok.value)
            } else {
                format!("{}{}{}", tok.key, tok.operator.symbol(), tok.value)
            };
            return true;
        }
        false
    }

    pub fn clear(&mut self) {
        self.tokens.clear(); self.terms.clear(); self.draft.clear();
        self.suggestions_open = false; self.highlighted_suggestion = 0;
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
        self.highlighted_suggestion = 0;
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

    /// Section heading matching the active autocomplete stage (`Filters`, `Operators`, or `Suggestions`).
    pub fn active_suggestion_header(&self) -> &'static str {
        if split_token_expr(&self.draft).is_some() { "Suggestions" }
        else if self.pending_operator_key().is_some() { "Operators" }
        else { "Filters" }
    }

    fn pending_operator_key(&self) -> Option<&FilterTokenSpec> {
        let key = self.draft.trim().strip_suffix(':')?;
        self.spec_for(key)
    }

    pub fn active_suggestions(&self) -> Vec<GlFilteredSearchSuggestion> {
        if let Some((key, _, val)) = split_token_expr(&self.draft) && let Some(spec) = self.spec_for(key) {
            let vq = val.to_ascii_lowercase();
            return spec.suggestions.iter()
                .filter(|s| vq.is_empty() || s.value.to_ascii_lowercase().contains(&vq) || s.title.to_ascii_lowercase().contains(&vq))
                .cloned().collect();
        }
        if let Some(spec) = self.pending_operator_key() {
            return spec.allowed_operators.iter()
                .map(|op| GlFilteredSearchSuggestion::new(op.symbol(), op.description()).secondary(op.symbol()))
                .collect();
        }
        let q = self.draft.trim().to_ascii_lowercase();
        self.specs.iter()
            .filter(|s| !(s.unique && self.tokens.iter().any(|t| t.key.eq_ignore_ascii_case(&s.key))))
            .filter(|s| q.is_empty() || s.key.to_ascii_lowercase().contains(&q) || s.title.to_ascii_lowercase().contains(&q))
            .map(|s| {
                let mut sg = GlFilteredSearchSuggestion::new(format!("{}:", s.key), s.title.clone()).secondary(s.key.clone());
                if let Some(ic) = &s.icon { sg = sg.icon(ic.clone()); }
                sg
            })
            .collect()
    }

    /// Apply a picked key (`key:`), operator (`=`, `!=`, `||`, `<`, `>`), or value suggestion.
    /// Returns `true` when a complete token was committed and callers should trigger submit.
    pub fn apply_suggestion(&mut self, picked_value: &str) -> bool {
        self.highlighted_suggestion = 0;
        if let Some(key) = picked_value.strip_suffix(':') && let Some(spec) = self.spec_for(key) {
            self.draft = if spec.allowed_operators.len() == 1 {
                format!("{}{}", spec.key, spec.allowed_operators[0].symbol())
            } else {
                format!("{}:", spec.key)
            };
            self.suggestions_open = !self.active_suggestions().is_empty();
            return false;
        }
        if let Some(spec) = self.pending_operator_key() && let Some(op) = FilterOperator::parse(picked_value) {
            if spec.allows(op) {
                self.draft = format!("{}{}", spec.key, op.symbol());
                self.suggestions_open = !self.active_suggestions().is_empty();
            }
            return false;
        }
        if let Some((key, op, val)) = split_token_expr(picked_value) && val.is_empty() && self.spec_for(key).is_some() {
            self.draft = format!("{key}{}", op.symbol());
            self.suggestions_open = !self.active_suggestions().is_empty();
            return false;
        }
        if let Some((key, op, _)) = split_token_expr(&self.draft) && self.spec_for(key).is_some() {
            let tok = GlFilteredSearchTokenData {
                key: key.to_string().into(),
                operator: op,
                value: picked_value.to_string().into(),
            };
            if self.push_token(tok).is_ok() {
                self.draft.clear();
                self.suggestions_open = false;
                return true;
            }
            return false;
        }
        self.draft = picked_value.to_string();
        self.suggestions_open = false;
        false
    }

    /// Handle `ArrowDown`/`ArrowUp`/`Enter`/`Escape` against active autocomplete suggestions.
    pub fn handle_suggestion_key(&mut self, key: &str) -> SuggestionKeyOutcome {
        let sugs = self.active_suggestions();
        match key {
            "escape" if self.suggestions_open => { self.suggestions_open = false; SuggestionKeyOutcome::Dismissed }
            "down" | "arrowdown" if !sugs.is_empty() => {
                self.highlighted_suggestion = if !self.suggestions_open {
                    self.suggestions_open = true; 0
                } else { (self.highlighted_suggestion + 1) % sugs.len() };
                SuggestionKeyOutcome::Moved
            }
            "up" | "arrowup" if !sugs.is_empty() => {
                self.highlighted_suggestion = if !self.suggestions_open {
                    self.suggestions_open = true; sugs.len() - 1
                } else { (self.highlighted_suggestion + sugs.len() - 1) % sugs.len() };
                SuggestionKeyOutcome::Moved
            }
            "enter" => {
                if self.suggestions_open && !sugs.is_empty() {
                    let val = sugs[self.highlighted_suggestion.min(sugs.len() - 1)].value.clone();
                    if self.apply_suggestion(val.as_ref()) { SuggestionKeyOutcome::Committed } else { SuggestionKeyOutcome::Advanced }
                } else {
                    SuggestionKeyOutcome::Submit
                }
            }
            _ => SuggestionKeyOutcome::Ignored,
        }
    }
}
