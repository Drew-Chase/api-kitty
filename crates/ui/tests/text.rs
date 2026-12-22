use super::{RunKind, digit_runs};

#[test]
fn digits_get_their_own_runs() {
    assert_eq!(
        digit_runs("Page 12 of 3"),
        [
            (RunKind::Letters, 5),
            (RunKind::Digits, 2),
            (RunKind::Letters, 4),
            (RunKind::Digits, 1)
        ]
    );
}

#[test]
fn run_lengths_cover_every_byte() {
    for text in ["", "42", "caf\u{e9} 7 \u{1f431}9"] {
        let total: usize = digit_runs(text).iter().map(|(_, len)| len).sum();
        assert_eq!(total, text.len());
    }
}
