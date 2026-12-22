use gpui_kit::{Context, IntoElement, ParentElement, Styled, div, px};
use kitten_ui::prelude::*;

use super::SettingsDialog;
use crate::commands;

const ROW_HEIGHT: f32 = 34.;

pub fn shortcut_text(keystroke: &str) -> String {
    let parts = keystroke.split('-').map(|part| {
        let mut characters = part.chars();
        let first = characters.next().map(|first| first.to_ascii_uppercase());
        first.into_iter().chain(characters).collect::<String>()
    });
    parts.collect::<Vec<_>>().join("+")
}

impl SettingsDialog {
    pub(super) fn shortcuts_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = commands::all().into_iter().map(|command| {
            let keys = command.keystroke().map(|keys| shortcut_text(&keys));
            let keys = match keys {
                Some(keys) => code(keys),
                None => code("No shortcut").color(cx.colors().muted),
            };
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(12.))
                .h(px(ROW_HEIGHT))
                .px(px(12.))
                .line_below(cx)
                .child(div().flex_1().min_w_0().child(code(command.title).truncate()))
                .child(keys)
        });
        div().flex().flex_col().children(rows.collect::<Vec<_>>())
    }
}
