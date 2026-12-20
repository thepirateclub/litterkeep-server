//! Проверки wildcard matcher и multi-pattern LIST.

use super::*;

#[test]
fn union_pattern_matches_any_alternative() {
    let union = imap::folder::ListPattern::Union(vec![
        imap::folder::ListPattern::Exact("INBOX".into()),
        imap::folder::ListPattern::OneLevel,
    ]);
    assert!(matches_pattern("INBOX", &union));
    assert!(matches_pattern("Drafts", &union));
    assert!(!matches_pattern("Drafts/2026", &union));
}

#[test]
fn percent_stops_at_delimiter_and_star_crosses_it() {
    let percent = imap::folder::ListPattern::Wildcard("Invoices/%".into());
    let star = imap::folder::ListPattern::Wildcard("Invoices/*".into());
    assert!(matches_pattern("Invoices/2026", &percent));
    assert!(!matches_pattern("Invoices/2026/January", &percent));
    assert!(matches_pattern("Invoices/2026/January", &star));
}

#[test]
fn exact_and_wildcard_patterns_match_legacy_decomposed_names() {
    let decomposed = "cafe\u{0301}";
    let exact = imap::folder::ListPattern::Exact(decomposed.to_owned());
    let wildcard = imap::folder::ListPattern::Wildcard(format!("{decomposed}*"));

    assert!(matches_pattern("café", &exact));
    assert!(matches_pattern("café/2026", &wildcard));
}
