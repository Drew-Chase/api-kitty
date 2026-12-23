pub mod button;
pub mod chip;
pub mod code_editor;
mod control;
pub mod dialog;
pub mod dock;
pub mod empty_state;
mod fonts;
pub mod frame;
pub mod icon;
pub mod key_value;
pub mod layout;
pub mod markdown;
pub mod mascot;
pub mod menu;
pub mod method;
pub mod pixel;
pub mod prelude;
pub mod progress;
pub mod row;
pub mod scroll;
pub mod segmented;
pub mod select;
mod sprite;
pub mod status;
pub mod status_button;
mod syntax;
pub mod table;
pub mod tabs;
pub mod text;
pub mod text_field;
pub mod text_view;
pub mod theme;
pub mod toast;
pub mod toggle;
pub mod tooltip;

use gpui_kit::App;

pub fn init(cx: &mut App) {
    fonts::load(cx);
    theme::init(cx);
    toast::init(cx);
    dock::init(cx);
}
