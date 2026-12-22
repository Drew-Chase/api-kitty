mod component_theme;
mod tokens;

use gpui_kit::{
    App, Global,
    base::{ReduceMotionPreference, set_reduce_motion_preference},
};

use crate::fonts;
pub use tokens::{Colors, FontTokens, SizeTokens, Tokens};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Appearance {
    #[default]
    Dark,
    Light,
}

impl Appearance {
    pub fn toggled(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    pub fn is_dark(self) -> bool {
        self == Self::Dark
    }

    pub fn colors(self) -> &'static Colors {
        let colors = &Tokens::embedded().color;
        match self {
            Self::Dark => &colors.dark,
            Self::Light => &colors.light,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InterfaceFont {
    #[default]
    Pixel,
    ClearMono,
    System,
}

impl InterfaceFont {
    pub const ALL: [Self; 3] = [Self::Pixel, Self::ClearMono, Self::System];

    pub fn name(self) -> &'static str {
        match self {
            Self::Pixel => "Pixel",
            Self::ClearMono => "Clear mono",
            Self::System => "System",
        }
    }

    pub fn family(self) -> &'static str {
        match self {
            Self::Pixel => fonts::PIXEL,
            Self::ClearMono => fonts::MONO,
            Self::System => fonts::SYSTEM,
        }
    }

    pub fn control_size(self) -> f32 {
        match self {
            Self::Pixel => 16.,
            Self::ClearMono => 13.,
            Self::System => 14.,
        }
    }

    pub fn label_size(self) -> f32 {
        match self {
            Self::Pixel => 14.,
            Self::ClearMono => 12.,
            Self::System => 13.,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub appearance: Appearance,
    pub interface_font: InterfaceFont,
    pub code_size: f32,
    pub reduce_motion: bool,
    pub show_mascot: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            appearance: Appearance::default(),
            interface_font: InterfaceFont::default(),
            code_size: Tokens::embedded().font.code,
            reduce_motion: false,
            show_mascot: true,
        }
    }
}

impl Global for Theme {}

impl Theme {
    pub fn global(cx: &App) -> Self {
        *cx.global::<Self>()
    }

    pub fn update(cx: &mut App, edit: impl FnOnce(&mut Self)) {
        let mut theme = Self::global(cx);
        edit(&mut theme);
        theme.install(cx);
    }

    pub fn install(self, cx: &mut App) {
        cx.set_global(self);
        set_reduce_motion_preference(self.motion_preference(), cx);
        component_theme::apply(&self, cx);
        cx.refresh_windows();
    }

    pub fn colors(&self) -> &'static Colors {
        self.appearance.colors()
    }

    fn motion_preference(&self) -> ReduceMotionPreference {
        if self.reduce_motion {
            ReduceMotionPreference::Reduce
        } else {
            ReduceMotionPreference::System
        }
    }
}

pub trait ThemeContext {
    fn colors(&self) -> &'static Colors;
}

impl ThemeContext for App {
    fn colors(&self) -> &'static Colors {
        Theme::global(self).colors()
    }
}

pub(crate) fn init(cx: &mut App) {
    Theme::default().install(cx);
}
