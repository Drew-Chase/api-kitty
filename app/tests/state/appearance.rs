use gpui_kit::WindowAppearance;
use kitten_storage::{InterfaceFont as SavedFont, Settings, ThemeChoice};
use kitten_ui::theme::{Appearance, InterfaceFont, Theme};

use super::theme_for;

#[test]
fn default_settings_match_the_default_theme() {
    assert_eq!(
        theme_for(&Settings::default(), WindowAppearance::Dark),
        Theme::default()
    );
}

#[test]
fn a_chosen_theme_wins_over_the_system() {
    let settings = Settings {
        theme: ThemeChoice::Light,
        interface_font: SavedFont::ClearMono,
        code_font_size: 900,
        ..Settings::default()
    };
    let theme = theme_for(&settings, WindowAppearance::Dark);
    assert_eq!(theme.appearance, Appearance::Light);
    assert_eq!(theme.interface_font, InterfaceFont::ClearMono);
    assert_eq!(theme.code_size, 32.);
    let followed = theme_for(&Settings::default(), WindowAppearance::VibrantLight);
    assert_eq!(followed.appearance, Appearance::Light);
}
