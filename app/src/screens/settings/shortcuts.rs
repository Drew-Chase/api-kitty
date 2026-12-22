use gpui_kit::{Context, IntoElement, Keystroke, ParentElement, Styled, component::kbd::Kbd, div, px};
use kitten_ui::prelude::*;

use super::SettingsDialog;
use crate::commands;

const ROW_HEIGHT: f32 = 34.;

impl SettingsDialog {
    pub(super) fn shortcuts_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let os = cx.platform_info().os;
        let rows = commands::all().into_iter().map(|command| {
            let keys = command
                .keystroke()
                .and_then(|keys| Keystroke::parse_with_os(&keys, os).ok());
            let keys = match keys {
                Some(keys) => code(Kbd::format(&keys)),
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
