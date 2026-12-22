use super::status_color;
use crate::theme::Appearance;

#[test]
fn the_first_digit_picks_the_color() {
    let colors = Appearance::Dark.colors();
    assert_eq!(status_color("201", colors), colors.ok);
    assert_eq!(status_color("304", colors), colors.redirect);
    assert_eq!(status_color("4XX", colors), colors.client);
    assert_eq!(status_color("500", colors), colors.server);
}

#[test]
fn a_default_or_missing_status_is_muted() {
    let colors = Appearance::Dark.colors();
    assert_eq!(status_color("default", colors), colors.muted);
    assert_eq!(status_color("", colors), colors.muted);
}
