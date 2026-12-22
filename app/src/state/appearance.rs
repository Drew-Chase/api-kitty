use gpui_kit::{App, WindowAppearance};
use kitten_storage::{InterfaceFont as SavedFont, Settings, ThemeChoice};
use kitten_ui::theme::{Appearance, InterfaceFont, Theme};

pub(super) fn apply(settings: &Settings, cx: &mut App) {
    let wanted = theme_for(settings, cx.window_appearance());
    if Theme::global(cx) != wanted {
        Theme::update(cx, |theme| *theme = wanted);
    }
}

fn theme_for(settings: &Settings, system: WindowAppearance) -> Theme {
    Theme {
        appearance: appearance(settings.theme, system),
        interface_font: match settings.interface_font {
            SavedFont::Pixel => InterfaceFont::Pixel,
            SavedFont::ClearMono => InterfaceFont::ClearMono,
            SavedFont::System => InterfaceFont::System,
        },
        code_size: f32::from(settings.code_font_size.clamp(8, 32)),
        reduce_motion: settings.reduce_motion,
        show_mascot: settings.show_mascot,
    }
}

fn appearance(choice: ThemeChoice, system: WindowAppearance) -> Appearance {
    match (choice, system) {
        (ThemeChoice::Dark, _) => Appearance::Dark,
        (ThemeChoice::Light, _) => Appearance::Light,
        (ThemeChoice::System, WindowAppearance::Dark | WindowAppearance::VibrantDark) => Appearance::Dark,
        (ThemeChoice::System, WindowAppearance::Light | WindowAppearance::VibrantLight) => Appearance::Light,
    }
}

#[cfg(test)]
#[path = "../../tests/state/appearance.rs"]
mod tests;
