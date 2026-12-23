use gpui_kit::{App, ElementId, IntoElement, ParentElement, SharedString, Styled, component::text::TextView, div, px};

use crate::{fonts, theme::ThemeContext};

const TEXT_SIZE: f32 = 13.;
const LINE_HEIGHT: f32 = 20.;

pub fn markdown<I: Into<ElementId>, S: Into<SharedString>>(id: I, text: S, cx: &App) -> impl IntoElement + use<I, S> {
    let content = TextView::markdown(id, text)
        .selectable(true)
        .on_link_click(|link, _, _, cx| open_page(link, cx));
    div()
        .w_full()
        .min_w_0()
        .font_family(fonts::MONO)
        .text_size(px(TEXT_SIZE))
        .line_height(px(LINE_HEIGHT))
        .text_color(cx.colors().text)
        .child(content)
}

fn open_page(link: &str, cx: &mut App) {
    if is_page(link) {
        cx.open_url(link);
    }
}

fn is_page(link: &str) -> bool {
    link.starts_with("https://") || link.starts_with("http://")
}

#[cfg(test)]
#[path = "../tests/markdown.rs"]
mod tests;
