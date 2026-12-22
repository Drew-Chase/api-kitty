use super::method_color;
use crate::theme::Appearance;

#[test]
fn known_methods_have_their_own_color_in_any_case() {
    let colors = Appearance::Dark.colors();
    assert_eq!(method_color("GET", colors), colors.get);
    assert_eq!(method_color("delete", colors), colors.delete);
}

#[test]
fn other_methods_are_muted() {
    let colors = Appearance::Light.colors();
    assert_eq!(method_color("TRACE", colors), colors.muted);
}
