//! Unit tests for bounded `GlFilteredSearchState` parsing, operator picker, keyboard nav,
//! and backspace editing.

use super::{
    FilterOperator, FilterParseError, FilterTokenSpec, GlFilteredSearchState,
    GlFilteredSearchSuggestion, GlFilteredSearchTokenData, SuggestionKeyOutcome,
    MAX_FILTER_QUERY_BYTES, MAX_FILTER_TOKENS,
};

fn sample_specs() -> Vec<FilterTokenSpec> {
    vec![
        FilterTokenSpec::new("author", "Author", &[FilterOperator::Is, FilterOperator::IsNot])
            .unique(true)
            .suggestions(vec![
                GlFilteredSearchSuggestion::new("@alice", "Alice"),
                GlFilteredSearchSuggestion::new("@bob", "Bob"),
            ]),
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

    let err = state.parse_query("author>@alice").unwrap_err();
    assert_eq!(
        err,
        FilterParseError::UnsupportedOperator { key: "author".into(), operator: FilterOperator::GreaterThan }
    );
}

#[test]
fn filtered_search_enforces_max_bytes_max_tokens_and_backspace_editing() {
    let mut state = GlFilteredSearchState::new(sample_specs());

    let huge = "a".repeat(MAX_FILTER_QUERY_BYTES + 1);
    assert_eq!(
        state.parse_query(&huge).unwrap_err(),
        FilterParseError::QueryTooLong { bytes: MAX_FILTER_QUERY_BYTES + 1, max: MAX_FILTER_QUERY_BYTES }
    );

    for i in 0..MAX_FILTER_TOKENS {
        state
            .push_token(GlFilteredSearchTokenData {
                key: "label".into(), operator: FilterOperator::Is, value: format!("l{i}").into(),
            })
            .unwrap();
    }
    let overflow = state.push_token(GlFilteredSearchTokenData {
        key: "label".into(), operator: FilterOperator::Is, value: "extra".into(),
    });
    assert_eq!(overflow, Err(FilterParseError::TooManyTokens { max: MAX_FILTER_TOKENS }));

    assert!(state.backspace_on_empty_draft());
    assert_eq!(state.tokens.len(), MAX_FILTER_TOKENS - 1);
    assert_eq!(state.draft, "label=l31");
}

#[test]
fn filtered_search_operator_picker_and_arrow_enter_selection_flow() {
    let mut state = GlFilteredSearchState::new(sample_specs());
    state.suggestions_open = true;

    // Step 1: Enter picks highlighted key ("author:") -> opens Operator picker.
    assert_eq!(state.handle_suggestion_key("enter"), SuggestionKeyOutcome::Advanced);
    assert_eq!(state.draft, "author:");
    assert_eq!(state.active_suggestion_header(), "Operators");
    let ops = state.active_suggestions();
    assert_eq!(ops.len(), 2);
    assert_eq!(ops[0].value.as_ref(), "=");
    assert_eq!(ops[1].value.as_ref(), "!=");

    // Step 2: ArrowDown highlights "!=", Enter advances to value suggestions ("author!=").
    assert_eq!(state.handle_suggestion_key("down"), SuggestionKeyOutcome::Moved);
    assert_eq!(state.highlighted_suggestion, 1);
    assert_eq!(state.handle_suggestion_key("enter"), SuggestionKeyOutcome::Advanced);
    assert_eq!(state.draft, "author!=");
    assert_eq!(state.active_suggestion_header(), "Suggestions");

    // Step 3: ArrowDown highlights "@bob", Enter commits `author!=@bob`.
    assert_eq!(state.handle_suggestion_key("down"), SuggestionKeyOutcome::Moved);
    assert_eq!(state.handle_suggestion_key("enter"), SuggestionKeyOutcome::Committed);
    assert!(state.draft.is_empty());
    assert_eq!(state.tokens.len(), 1);
    assert_eq!(state.tokens[0].key.as_ref(), "author");
    assert_eq!(state.tokens[0].operator, FilterOperator::IsNot);
    assert_eq!(state.tokens[0].value.as_ref(), "@bob");

    // Values containing spaces are committed intact without splitting and re-quoted on backspace.
    let mut spaced = GlFilteredSearchState::new(vec![
        FilterTokenSpec::new("label", "Label", &[FilterOperator::Is])
            .suggestions(vec![GlFilteredSearchSuggestion::new("In Progress", "In Progress")]),
    ]);
    assert!(!spaced.apply_suggestion("label:"));
    assert_eq!(spaced.draft, "label=");
    assert!(spaced.apply_suggestion("In Progress"));
    assert_eq!(spaced.tokens.len(), 1);
    assert!(spaced.terms.is_empty());
    assert_eq!(spaced.tokens[0].value.as_ref(), "In Progress");
    assert!(spaced.backspace_on_empty_draft());
    assert_eq!(spaced.draft, "label=\"In Progress\"");

    // Legacy direct `key=` pick still works seamlessly.
    let mut legacy = GlFilteredSearchState::new(sample_specs());
    assert!(!legacy.apply_suggestion("author="));
    assert_eq!(legacy.draft, "author=");
    assert!(legacy.apply_suggestion("@alice"));
    assert_eq!(legacy.tokens[0].operator, FilterOperator::Is);
    assert_eq!(legacy.tokens[0].value.as_ref(), "@alice");
}
