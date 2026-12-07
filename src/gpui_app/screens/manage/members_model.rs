use crate::gitlab::time_util::format_short_date;
use crate::gitlab::{
    access_level_slug, MemberSortField, MemberTab, ProjectMember, SortDir, ACCESS_OWNER,
};

use super::super::super::pajamas::search::{
    FilterOperator, FilterTokenSpec, GlFilteredSearchState, GlFilteredSearchSuggestion,
};

pub const MEMBERS_PER_PAGE: usize = 20;

pub fn member_filter_specs() -> Vec<FilterTokenSpec> {
    const EQ_OPS: &[FilterOperator] = &[FilterOperator::Is, FilterOperator::IsNot];
    vec![
        FilterTokenSpec::new("membership", "Membership", EQ_OPS)
            .unique(true)
            .suggestions(vec![
                GlFilteredSearchSuggestion::new("direct", "Direct"),
                GlFilteredSearchSuggestion::new("inherited", "Inherited"),
            ]),
        FilterTokenSpec::new("role", "Role", EQ_OPS)
            .unique(true)
            .suggestions(vec![
                GlFilteredSearchSuggestion::new("owner", "Owner"),
                GlFilteredSearchSuggestion::new("maintainer", "Maintainer"),
                GlFilteredSearchSuggestion::new("developer", "Developer"),
                GlFilteredSearchSuggestion::new("reporter", "Reporter"),
                GlFilteredSearchSuggestion::new("planner", "Planner"),
                GlFilteredSearchSuggestion::new("guest", "Guest"),
                GlFilteredSearchSuggestion::new("minimal", "Minimal Access"),
            ]),
        FilterTokenSpec::new("state", "State", EQ_OPS)
            .unique(true)
            .suggestions(vec![
                GlFilteredSearchSuggestion::new("active", "Active"),
                GlFilteredSearchSuggestion::new("blocked", "Blocked"),
            ]),
    ]
}

pub fn member_matches_filters(
    member: &ProjectMember,
    tab: MemberTab,
    filter: &GlFilteredSearchState,
) -> bool {
    if tab == MemberTab::Direct && !member.is_direct {
        return false;
    }
    for tok in &filter.tokens {
        let val = tok.value.trim().to_ascii_lowercase();
        let matched = match tok.key.to_ascii_lowercase().as_str() {
            "membership" => match val.as_str() {
                "direct" => member.is_direct,
                "inherited" => !member.is_direct,
                _ => true,
            },
            "role" => access_level_slug(member.effective_access_level) == val,
            "state" => match val.as_str() {
                "blocked" => member.is_blocked(),
                "active" => !member.is_blocked(),
                _ => true,
            },
            _ => true,
        };
        let keep = match tok.operator {
            FilterOperator::IsNot => !matched,
            _ => matched,
        };
        if !keep {
            return false;
        }
    }
    let mut text_parts: Vec<String> = filter.terms.iter().map(|s| s.to_ascii_lowercase()).collect();
    let draft = filter.draft.trim().to_ascii_lowercase();
    if !draft.is_empty() && !draft.contains('=') {
        text_parts.push(draft);
    }
    for term in text_parts {
        let name_hit = member.name.to_ascii_lowercase().contains(&term);
        let user_hit = member.username.to_ascii_lowercase().contains(&term);
        if !name_hit && !user_hit {
            return false;
        }
    }
    true
}

pub fn filter_and_sort_members(
    members: &[ProjectMember],
    tab: MemberTab,
    filter: &GlFilteredSearchState,
    sort_field: MemberSortField,
    sort_dir: SortDir,
) -> Vec<ProjectMember> {
    let mut out: Vec<ProjectMember> = members
        .iter()
        .filter(|m| member_matches_filters(m, tab, filter))
        .cloned()
        .collect();
    out.sort_by(|a, b| {
        let ord = match sort_field {
            MemberSortField::Account => a
                .name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.username.to_lowercase().cmp(&b.username.to_lowercase())),
            MemberSortField::Role => a
                .effective_access_level
                .cmp(&b.effective_access_level)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
            MemberSortField::AccessGranted => {
                opt_str_cmp(a.access_granted_at.as_deref(), b.access_granted_at.as_deref())
            }
            MemberSortField::LastActivity => {
                opt_str_cmp(a.last_activity_on.as_deref(), b.last_activity_on.as_deref())
            }
            MemberSortField::Expiration => {
                opt_str_cmp(a.expires_at.as_deref(), b.expires_at.as_deref())
            }
        };
        let dir_ord = match sort_dir {
            SortDir::Asc => ord,
            SortDir::Desc => ord.reverse(),
        };
        dir_ord.then_with(|| a.id.cmp(&b.id))
    });
    out
}

fn opt_str_cmp(a: Option<&str>, b: Option<&str>) -> std::cmp::Ordering {
    a.unwrap_or("").cmp(b.unwrap_or(""))
}

pub fn paginate_slice<T: Clone>(items: &[T], page: usize, per_page: usize) -> (Vec<T>, usize, usize) {
    let per = per_page.max(1);
    let total_pages = items.len().div_ceil(per).max(1);
    let cur = page.clamp(1, total_pages);
    let start = (cur - 1) * per;
    let end = (start + per).min(items.len());
    (items[start..end].to_vec(), cur, total_pages)
}

pub fn format_member_date(raw: Option<&str>) -> String {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        Some(iso) => format_short_date(iso),
        None => "—".into(),
    }
}

/// Convert a GitLab status emoji shortcode (e.g. `"palm_tree"`) to Unicode, passing through
/// Unicode emojis unchanged and omitting unmapped ASCII shortcodes so raw text never leaks.
pub fn status_emoji_display(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim().trim_matches(':');
    if s.is_empty() { return None; }
    if !s.is_ascii() { return Some(s.to_string()); }
    let mapped = match s {
        "palm_tree" => "🌴", "speech_balloon" => "💬", "house_with_garden" | "house" => "🏡",
        "airplane" => "✈️", "face_with_thermometer" | "sick" => "🤒", "rocket" => "🚀",
        "laptop" | "computer" => "💻", "coffee" => "☕", "headphones" => "🎧",
        "calendar" | "date" => "📅", "no_entry" | "no_entry_sign" => "⛔",
        "red_circle" | "busy" => "🔴", "green_heart" => "💚", "smile" | "grinning" => "😄",
        "sparkles" => "✨", "fire" => "🔥", "heart" => "❤️", "tada" => "🎉", "eyes" => "👀",
        "zzz" => "💤", "hammer_and_wrench" | "wrench" => "🛠️", "bulb" => "💡",
        "books" | "book" => "📚", "baby" => "👶", "beach_umbrella" => "🏖️",
        _ => return None,
    };
    Some(mapped.to_string())
}

pub fn direct_owner_count(members: &[ProjectMember]) -> usize {
    members
        .iter()
        .filter(|m| m.is_direct && m.direct_access_level.unwrap_or(m.effective_access_level) >= ACCESS_OWNER)
        .count()
}

pub fn is_sole_direct_owner(member: &ProjectMember, all_members: &[ProjectMember]) -> bool {
    member.is_direct && member.direct_access_level.unwrap_or(member.effective_access_level) >= ACCESS_OWNER && direct_owner_count(all_members) <= 1
}

pub fn can_edit_direct_member(
    member: &ProjectMember, all_members: &[ProjectMember], can_manage: bool, caller_level: u32, current_user_id: Option<u64>,
) -> bool {
    let Some(me) = current_user_id else { return false; };
    let direct_lvl = member.direct_access_level.unwrap_or(member.effective_access_level);
    can_manage && member.is_direct && member.id != me && direct_lvl <= caller_level && !is_sole_direct_owner(member, all_members)
}

pub fn members_web_url(project_web_url: &str) -> Option<String> {
    let trimmed = project_web_url.trim().trim_end_matches('/');
    (!trimmed.is_empty()).then(|| format!("{trimmed}/-/project_members"))
}
