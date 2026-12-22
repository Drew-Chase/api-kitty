use super::Step;

#[test]
fn stepping_wraps_and_skips_what_is_not_available() {
    let available = |index| index != 1;
    assert_eq!(Step::Next.from(Some(0), available, 4), Some(2));
    assert_eq!(Step::Next.from(Some(3), available, 4), Some(0));
    assert_eq!(Step::Previous.from(Some(2), available, 4), Some(0));
    assert_eq!(Step::Previous.from(Some(0), available, 4), Some(3));
}

#[test]
fn without_a_current_item_stepping_starts_at_an_end() {
    assert_eq!(Step::Next.from(None, |_| true, 3), Some(0));
    assert_eq!(Step::Previous.from(None, |_| true, 3), Some(2));
    assert_eq!(Step::Last.from(Some(0), |_| true, 3), Some(2));
}

#[test]
fn nothing_available_means_no_step() {
    assert_eq!(Step::Next.from(None, |_| true, 0), None);
    assert_eq!(Step::First.from(Some(1), |_| false, 3), None);
}
