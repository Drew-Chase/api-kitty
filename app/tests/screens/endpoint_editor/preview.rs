use gpui_kit::HighlightStyle;

use super::styles_within;

#[test]
fn styles_are_cut_to_their_line() {
    let plain = HighlightStyle::default();
    let styles = [(0..4, plain), (4..12, plain), (12..20, plain)];
    let ranges: Vec<_> = styles_within(&styles, &(6..14))
        .into_iter()
        .map(|(range, _)| range)
        .collect();
    assert_eq!(ranges, [0..6, 6..8]);
}
