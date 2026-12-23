use std::sync::LazyLock;

use gpui_kit::{App, Hsla, IntoElement, RenderOnce, Window};

use crate::sprite::Sprite;

macro_rules! icons {
    ($($variant:ident => $file:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Icon {
            $($variant),+
        }

        impl Icon {
            pub const ALL: &[Self] = &[$(Self::$variant),+];

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $file),+
                }
            }

            fn svg(self) -> &'static str {
                match self {
                    $(Self::$variant => include_str!(concat!("../../../.design/assets/icons/", $file, ".svg"))),+
                }
            }
        }
    };
}

icons! {
    Braces => "braces",
    Check => "check",
    Close => "close",
    Code => "code",
    Copy => "copy",
    Device => "device",
    Down => "down",
    Error => "error",
    File => "file",
    Folder => "folder",
    Gear => "gear",
    Globe => "globe",
    History => "history",
    Inbox => "inbox",
    Layout => "layout",
    Link => "link",
    Lock => "lock",
    Maximize => "maximize",
    Minimize => "minimize",
    Moon => "moon",
    More => "more",
    Paw => "paw",
    Pencil => "pencil",
    Plus => "plus",
    Reset => "reset",
    Restore => "restore",
    Right => "right",
    Save => "save",
    Search => "search",
    Send => "send",
    Sun => "sun",
    Tag => "tag",
    Trash => "trash",
    Warn => "warn",
    Zoom => "zoom",
}

impl Icon {
    fn sprite(self) -> &'static Sprite {
        static SPRITES: LazyLock<Vec<Sprite>> =
            LazyLock::new(|| Icon::ALL.iter().map(|icon| Sprite::embedded(icon.svg())).collect());
        &SPRITES[self as usize]
    }
}

pub fn icon(icon: Icon) -> IconView {
    IconView {
        icon,
        color: None,
        scale: 2,
    }
}

#[derive(IntoElement)]
pub struct IconView {
    icon: Icon,
    color: Option<Hsla>,
    scale: u8,
}

impl IconView {
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn scale(mut self, scale: u8) -> Self {
        self.scale = scale;
        self
    }
}

impl RenderOnce for IconView {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        self.icon.sprite().element(f32::from(self.scale), Some(color))
    }
}

#[cfg(test)]
#[path = "../tests/icon.rs"]
mod tests;
