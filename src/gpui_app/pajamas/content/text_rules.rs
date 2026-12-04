//! Pajamas UI text, verb tenses, and punctuation helpers (`design.gitlab.com/content/`).

/// Normalize a UI label to Pajamas sentence case (capitalizes first character, preserves acronyms).
pub fn to_sentence_case(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed.is_empty() { return String::new(); }
    let mut words = trimmed.split_whitespace();
    let Some(first) = words.next() else { return String::new(); };
    let mut out = capitalize_first(first);
    for w in words {
        out.push(' ');
        if is_acronym(w) { out.push_str(w); } else { out.push_str(&w.to_ascii_lowercase()); }
    }
    out
}

fn capitalize_first(word: &str) -> String {
    if is_acronym(word) { return word.to_string(); }
    let mut chars = word.chars();
    let Some(c) = chars.next() else { return String::new(); };
    let mut s = c.to_uppercase().to_string();
    s.push_str(&chars.as_str().to_ascii_lowercase());
    s
}

fn is_acronym(word: &str) -> bool {
    let letters: Vec<char> = word.chars().filter(|c| c.is_alphabetic()).collect();
    letters.len() >= 2 && letters.iter().all(|c| c.is_ascii_uppercase())
}

/// Pajamas count + noun pluralization (`1 job` vs `3 jobs`).
pub fn pluralize(count: u64, singular: &str, plural: &str) -> String {
    if count == 1 { format!("1 {singular}") } else { format!("{count} {plural}") }
}

/// Format an English list with the Pajamas Oxford comma (`a, b, and c`).
pub fn oxford_list(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [a] => (*a).to_string(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// Pajamas compact metric count abbreviation (`999`, `1.2k`, `3.4m`, `1.0b`).
pub fn format_count_short(count: u64) -> String {
    if count >= 1_000_000_000 {
        format!("{:.1}b", count as f64 / 1_000_000_000.0)
    } else if count >= 1_000_000 {
        format!("{:.1}m", count as f64 / 1_000_000.0)
    } else if count >= 1_000 {
        format!("{:.1}k", count as f64 / 1_000.0)
    } else {
        count.to_string()
    }
}

/// Pajamas punctuation rule: omit trailing periods on single-sentence labels, tooltips, and buttons.
pub fn strip_trailing_period(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.ends_with('.') && !trimmed.ends_with("...") && trimmed.matches('.').count() == 1 {
        trimmed.trim_end_matches('.').to_string()
    } else {
        trimmed.to_string()
    }
}

/// Pajamas punctuation rule: end multi-sentence alert/banner descriptions with terminal punctuation.
pub fn ensure_sentence_punctuation(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() { return String::new(); }
    if matches!(trimmed.chars().last(), Some('.' | '!' | '?')) {
        trimmed.to_string()
    } else {
        format!("{trimmed}.")
    }
}

/// Compose an imperative present-tense Pajamas action button label (e.g. `Create merge request`).
pub fn verb_action_label(verb: &str, object: &str) -> String {
    strip_trailing_period(&to_sentence_case(&format!("{verb} {object}")))
}
