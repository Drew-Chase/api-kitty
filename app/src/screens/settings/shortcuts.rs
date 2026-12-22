use gpui_kit::{Context, IntoElement, ParentElement, Styled, div, px};
use kitten_ui::prelude::*;

use super::SettingsDialog;
use crate::commands;

const ROW_HEIGHT: f32 = 34.;

impl SettingsDialog {
    pub(super) fn shortcuts_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = commands::all().into_iter().map(|command| {
            let keys = match command.shortcut_text() {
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
