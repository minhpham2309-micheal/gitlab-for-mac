//! Pajamas Search & Filtered Search (`GlSearchBoxByType`, `GlSearchBoxByClick`, `GlFilteredSearch`).

pub mod filtered_search_model;
pub mod filtered_search_suggestions;
pub mod filtered_search_token;
pub mod filtered_search_types;
pub mod filtered_search_view;
pub mod search_box_click;
pub mod search_box_type;

#[cfg(test)]
mod tests;

pub use self::filtered_search_model::{
    FilterOperator, FilterParseError, FilterTokenSpec, GlFilteredSearchState,
    GlFilteredSearchTokenData, SuggestionKeyOutcome, MAX_FILTER_QUERY_BYTES, MAX_FILTER_TOKENS,
};
pub use self::filtered_search_suggestions::{
    GlFilteredSearchSuggestion, GlFilteredSearchSuggestionList,
};
pub use self::filtered_search_token::{
    GlFilteredSearchTerm, GlFilteredSearchToken, GlFilteredSearchTokenSegment,
};
pub use self::filtered_search_view::GlFilteredSearch;
pub use self::search_box_click::GlSearchBoxByClick;
pub use self::search_box_type::GlSearchBoxByType;
