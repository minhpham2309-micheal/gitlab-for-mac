//! Pajamas Content Standards (4/4: Date and time, UI text, Verb tenses, Punctuation).

pub mod datetime;
pub mod text_rules;

#[cfg(test)]
mod tests;

pub use self::datetime::{
    format_absolute_date, format_absolute_datetime, format_duration, format_iso8601_utc,
    format_relative, format_smart_timestamp, format_tooltip_utc, unix_secs_to_utc, UtcDateTime,
};
pub use self::text_rules::{
    ensure_sentence_punctuation, format_count_short, oxford_list, pluralize,
    strip_trailing_period, to_sentence_case, verb_action_label,
};
