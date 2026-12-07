//! Unit tests for bounded `GlFilteredSearchState` parsing, operator gating, and backspace edit.

use super::{
    FilterOperator, FilterParseError, FilterTokenSpec, GlFilteredSearchState,
    GlFilteredSearchSuggestion, GlFilteredSearchTokenData, MAX_FILTER_QUERY_BYTES,
    MAX_FILTER_TOKENS,
};

fn sample_specs() -> Vec<FilterTokenSpec> {
    vec![
        FilterTokenSpec::new("author", "Author", &[FilterOperator::Is, FilterOperator::IsNot])
            .unique(true)
            .suggestions(vec![GlFilteredSearchSuggestion::new("@alice", "Alice")]),
        FilterTokenSpec::new("label", "Label", &[FilterOperator::Is, FilterOperator::IsNot, FilterOperator::Or]),
    ]
}

#[test]
fn filtered_search_parses_tokens_enforces_allowed_operators_and_roundtrips() {
    let mut state = GlFilteredSearchState::new(sample_specs());
    state.parse_query("author=@alice label!=bug \"login crash\"").unwrap();
    assert_eq!(state.tokens.len(), 2);
    assert_eq!(state.tokens[0].key.as_ref(), "author");
    assert_eq!(state.tokens[0].operator, FilterOperator::Is);
    assert_eq!(state.tokens[1].operator, FilterOperator::IsNot);
    assert_eq!(state.terms.len(), 1);
    assert_eq!(state.terms[0].as_ref(), "login crash");
    assert!(state.serialize_query().contains("author=@alice"));

    // Operator not in `allowed_operators` is rejected cleanly.
    let err = state.parse_query("author>@alice").unwrap_err();
    assert_eq!(
        err,
        FilterParseError::UnsupportedOperator { key: "author".into(), operator: FilterOperator::GreaterThan }
    );
}

#[test]
fn filtered_search_enforces_max_bytes_max_tokens_and_backspace_editing() {
    let mut state = GlFilteredSearchState::new(sample_specs());

    // Reject oversized query (> 2048 bytes).
    let huge = "a".repeat(MAX_FILTER_QUERY_BYTES + 1);
    assert_eq!(
        state.parse_query(&huge).unwrap_err(),
        FilterParseError::QueryTooLong { bytes: MAX_FILTER_QUERY_BYTES + 1, max: MAX_FILTER_QUERY_BYTES }
    );

    // Reject > 32 tokens.
    for i in 0..MAX_FILTER_TOKENS {
        state
            .push_token(GlFilteredSearchTokenData {
                key: "label".into(),
                operator: FilterOperator::Is,
                value: format!("l{i}").into(),
            })
            .unwrap();
    }
    let overflow = state.push_token(GlFilteredSearchTokenData {
        key: "label".into(),
        operator: FilterOperator::Is,
        value: "extra".into(),
    });
    assert_eq!(overflow, Err(FilterParseError::TooManyTokens { max: MAX_FILTER_TOKENS }));

    // Backspace on empty draft restores last token into editable draft.
    assert!(state.backspace_on_empty_draft());
    assert_eq!(state.tokens.len(), MAX_FILTER_TOKENS - 1);
    assert_eq!(state.draft, "label=l31");
}

#[test]
fn filtered_search_apply_suggestion_preserves_key_prefix_and_commits_token() {
    let mut state = GlFilteredSearchState::new(sample_specs());
    // Step 1: picking a token key opens value suggestions with `author=`.
    let committed_key = state.apply_suggestion("author=");
    assert!(!committed_key);
    assert_eq!(state.draft, "author=");
    assert!(state.suggestions_open);
    let value_sugs = state.active_suggestions();
    assert_eq!(value_sugs.len(), 1);
    assert_eq!(value_sugs[0].value.as_ref(), "@alice");

    // Step 2: picking a value preserves `author=` prefix and commits the token.
    let committed_val = state.apply_suggestion("@alice");
    assert!(committed_val);
    assert!(state.draft.is_empty());
    assert_eq!(state.tokens.len(), 1);
    assert_eq!(state.tokens[0].key.as_ref(), "author");
    assert_eq!(state.tokens[0].value.as_ref(), "@alice");
}
