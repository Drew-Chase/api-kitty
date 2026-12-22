use super::*;

#[test]
fn an_empty_query_matches_everything_equally() {
    assert_eq!(score("", "POST /visits"), Some(0));
    assert_eq!(score("   ", "anything"), Some(0));
}

#[test]
fn letters_must_appear_in_order() {
    assert!(score("vis", "/visits").is_some());
    assert!(score("sv", "/visits").is_none());
    assert!(score("zz", "/visits").is_none());
}

#[test]
fn matching_ignores_case() {
    assert!(score("VISIT", "/visits").is_some());
    assert!(score("visits", "/VISITS").is_some());
}

#[test]
fn spaces_in_the_query_are_ignored() {
    assert_eq!(
        score("new endpoint", "Newendpoint"),
        score("newendpoint", "Newendpoint")
    );
}

#[test]
fn a_contiguous_match_beats_a_scattered_one() {
    let contiguous = score("visit", "book a visit").unwrap_or_default();
    let scattered = score("visit", "vxixsxixt").unwrap_or_default();
    assert!(contiguous > scattered);
}

#[test]
fn a_match_at_a_word_start_beats_one_inside_a_word() {
    let word_start = score("ca", "list cats").unwrap_or_default();
    let inside = score("ca", "visualcase").unwrap_or_default();
    assert!(word_start > inside);
}

#[test]
fn a_query_longer_than_the_text_does_not_match() {
    assert!(score("visitss", "visits").is_none());
}
