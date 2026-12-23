use gpui_kit::{Context, IntoElement, ParentElement, Styled, div, px};
use kitten_storage::{InterfaceFont as SavedFont, ThemeChoice};
use kitten_ui::{prelude::*, segmented::Choice, theme::Theme};

use super::SettingsDialog;
use super::editor::code_size_row;
use super::row::setting_row;
use crate::commands::ResetLayout;
use crate::window_frame;

const CARD_WIDTH: f32 = 150.;
const CARD_HEIGHT: f32 = 85.;
const SYSTEM_FRAME_HINT: &str = if window_frame::CHANGES_WHILE_OPEN {
    "Your system draws the title bar and window buttons"
} else {
    "Your system draws the title bar and window buttons. Changes the next time you open the app"
};
const THEMES: [(ThemeChoice, Appearance, &str); 2] = [
    (ThemeChoice::Dark, Appearance::Dark, "Night"),
    (ThemeChoice::Light, Appearance::Light, "Day"),
];
const FONTS: [(SavedFont, InterfaceFont); 3] = [
    (SavedFont::Pixel, InterfaceFont::Pixel),
    (SavedFont::ClearMono, InterfaceFont::ClearMono),
    (SavedFont::System, InterfaceFont::System),
];

impl SettingsDialog {
    pub(super) fn appearance_page(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let settings = self.state.settings.read(cx).current().clone();
        let match_system = Switch::new("match-system", settings.theme == ThemeChoice::System)
            .accessible_label("Match system theme")
            .on_change(cx.listener(|dialog, on: &bool, _, cx| dialog.follow_system(*on, cx)));
        let kitten = Switch::new("show-mascot", settings.show_mascot)
            .accessible_label("Show the kitten")
            .on_change(cx.listener(|dialog, on: &bool, _, cx| {
                let on = *on;
                dialog.change(move |settings| settings.show_mascot = on, cx);
            }));
        let motion = Switch::new("reduce-motion", settings.reduce_motion)
            .accessible_label("Reduce motion")
            .on_change(cx.listener(|dialog, on: &bool, _, cx| {
                let on = *on;
                dialog.change(move |settings| settings.reduce_motion = on, cx);
            }));
        let system_frame = Switch::new("system-window-frame", settings.system_window_frame)
            .accessible_label("Use the system window frame")
            .on_change(cx.listener(|dialog, on: &bool, _, cx| {
                let on = *on;
                dialog.change(move |settings| settings.system_window_frame = on, cx);
            }));
        let reset = Button::new("reset-layout", "Reset layout")
            .icon(Icon::Reset)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(ResetLayout), cx));
        div()
            .flex()
            .flex_col()
            .child(setting_row(
                "Theme",
                "Pick one, or match your system below",
                self.theme_cards(settings.theme, cx),
                cx,
            ))
            .child(setting_row(
                "Match system theme",
                "Switches when your system does",
                match_system,
                cx,
            ))
            .child(setting_row(
                "Interface font",
                "For buttons, tabs and headings",
                self.font_choice(settings.interface_font, cx),
                cx,
            ))
            .child(code_size_row(self, "appearance-code-size", cx))
            .child(setting_row(
                "Show the kitten",
                "In empty panels and the status bar",
                kitten,
                cx,
            ))
            .child(setting_row("Reduce motion", "Stops the sending animation", motion, cx))
            .child(setting_row(
                "Use the system window frame",
                SYSTEM_FRAME_HINT,
                system_frame,
                cx,
            ))
            .child(setting_row(
                "Panel layout",
                "Put every panel back where it started",
                reset,
                cx,
            ))
    }

    pub(super) fn follow_system(&self, follows: bool, cx: &mut Context<Self>) {
        let shown = match Theme::global(cx).appearance {
            Appearance::Dark => ThemeChoice::Dark,
            Appearance::Light => ThemeChoice::Light,
        };
        let theme = if follows { ThemeChoice::System } else { shown };
        self.change(move |settings| settings.theme = theme, cx);
    }

    fn theme_cards(&self, chosen: ThemeChoice, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let selected = THEMES.iter().position(|(theme, ..)| *theme == chosen);
        THEMES
            .iter()
            .fold(
                SegmentedControl::new("theme", "Theme", selected),
                |control, (_, appearance, name)| control.choice(theme_card(*appearance, name)),
            )
            .on_select(cx.listener(|dialog, index: &usize, _, cx| {
                if let Some((theme, ..)) = THEMES.get(*index) {
                    let theme = *theme;
                    dialog.change(move |settings| settings.theme = theme, cx);
                }
            }))
    }

    fn font_choice(&self, chosen: SavedFont, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let selected = FONTS.iter().position(|(saved, _)| *saved == chosen);
        FONTS
            .iter()
            .fold(
                SegmentedControl::new("interface-font", "Interface font", selected),
                |control, (_, font)| control.choice(Choice::new(font.name()).in_font(*font)),
            )
            .on_select(cx.listener(|dialog, index: &usize, _, cx| {
                if let Some((saved, _)) = FONTS.get(*index) {
                    let saved = *saved;
                    dialog.change(move |settings| settings.interface_font = saved, cx);
                }
            }))
    }
}

fn theme_card(appearance: Appearance, name: &'static str) -> Choice {
    let colors = appearance.colors();
    let content = div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .w(px(CARD_WIDTH))
        .h(px(CARD_HEIGHT))
        .child(logo().appearance(appearance).scale(2))
        .child(subheading(name).color(colors.text));
    Choice::new(name).preview(content, PixelBox::new(colors.bg, colors.border))
}
