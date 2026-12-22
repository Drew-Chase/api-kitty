use gpui_kit::component::ThemeMode;

use super::highlight_theme;
use crate::theme::Appearance;

#[test]
fn the_highlight_theme_builds_for_both_themes() {
    for (appearance, mode) in [
        (Appearance::Dark, ThemeMode::Dark),
        (Appearance::Light, ThemeMode::Light),
    ] {
        assert_eq!(highlight_theme(appearance.colors(), mode).name, "API Kitten");
    }
}
