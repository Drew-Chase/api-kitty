use std::sync::LazyLock;

use gpui_kit::{App, IntoElement, ParentElement, RenderOnce, Styled, Window, div};

use crate::{
    sprite::Sprite,
    theme::{Appearance, Theme},
};

macro_rules! themed_drawings {
    ($folder:literal, $($name:literal),+) => {
        [$((
            include_str!(concat!("../../../.design/assets/", $folder, "/", $name, "-dark.svg")),
            include_str!(concat!("../../../.design/assets/", $folder, "/", $name, "-light.svg")),
        )),+]
    };
}

struct ThemedSprite {
    dark: Sprite,
    light: Sprite,
}

impl ThemedSprite {
    fn embedded((dark, light): (&str, &str)) -> Self {
        Self {
            dark: Sprite::embedded(dark),
            light: Sprite::embedded(light),
        }
    }

    fn for_appearance(&self, appearance: Appearance) -> &Sprite {
        match appearance {
            Appearance::Dark => &self.dark,
            Appearance::Light => &self.light,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mascot {
    Idle,
    Sending,
    Success,
    Client,
    Server,
    Offline,
}

impl Mascot {
    pub const ALL: [Self; 6] = [
        Self::Idle,
        Self::Sending,
        Self::Success,
        Self::Client,
        Self::Server,
        Self::Offline,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Sending => "sending",
            Self::Success => "success",
            Self::Client => "client",
            Self::Server => "server",
            Self::Offline => "offline",
        }
    }

    pub fn for_status(status: u16) -> Self {
        match status {
            400..=499 => Self::Client,
            500.. => Self::Server,
            _ => Self::Success,
        }
    }

    fn sprite(self, appearance: Appearance) -> &'static Sprite {
        static SPRITES: LazyLock<Vec<ThemedSprite>> = LazyLock::new(|| {
            themed_drawings!("mascot", "idle", "sending", "success", "client", "server", "offline")
                .map(ThemedSprite::embedded)
                .into()
        });
        SPRITES[self as usize].for_appearance(appearance)
    }
}

pub fn mascot(state: Mascot) -> MascotView {
    MascotView { state, scale: 1 }
}

#[derive(IntoElement)]
pub struct MascotView {
    state: Mascot,
    scale: u8,
}

impl MascotView {
    pub fn scale(mut self, scale: u8) -> Self {
        self.scale = scale;
        self
    }
}

impl RenderOnce for MascotView {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = Theme::global(cx);
        let sprite = self.state.sprite(theme.appearance);
        div()
            .flex_none()
            .children(theme.show_mascot.then(|| sprite.element(f32::from(self.scale), None)))
    }
}

pub fn logo() -> Logo {
    Logo {
        appearance: None,
        scale: 2,
    }
}

#[derive(IntoElement)]
pub struct Logo {
    appearance: Option<Appearance>,
    scale: u8,
}

impl Logo {
    pub fn appearance(mut self, appearance: Appearance) -> Self {
        self.appearance = Some(appearance);
        self
    }

    pub fn scale(mut self, scale: u8) -> Self {
        self.scale = scale;
        self
    }

    fn sprite(appearance: Appearance) -> &'static Sprite {
        static SPRITE: LazyLock<ThemedSprite> = LazyLock::new(|| {
            let [drawing] = themed_drawings!("logo", "logo");
            ThemedSprite::embedded(drawing)
        });
        SPRITE.for_appearance(appearance)
    }
}

impl RenderOnce for Logo {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let appearance = self.appearance.unwrap_or(Theme::global(cx).appearance);
        Self::sprite(appearance).element(f32::from(self.scale), None)
    }
}

#[cfg(test)]
#[path = "../tests/mascot.rs"]
mod tests;
