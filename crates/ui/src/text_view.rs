use std::{ops::Range, sync::Arc};

use gpui_kit::{
    App, ClipboardItem, Context, FocusHandle, Focusable, HighlightStyle, InteractiveElement, IntoElement, KeyDownEvent,
    ListHorizontalSizingBehavior, ParentElement, Render, Role, ScrollStrategy, SharedString,
    StatefulInteractiveElement, Styled, StyledText, UniformListScrollHandle, Window,
    component::scroll::ScrollableElement, div, prelude::FluentBuilder, px, uniform_list,
};

use crate::{
    code_editor::{CodeLanguage, line_height},
    fonts,
    pixel::FocusRing,
    syntax::{json_ends_in_string, json_tokens},
    text::note,
    theme::{Theme, ThemeContext},
};

const LONGEST_ROW: usize = 400;
const PAGE: usize = 30;

#[derive(Clone, Debug, PartialEq, Eq)]
struct TextRow {
    range: Range<usize>,
    line_number: Option<usize>,
    starts_in_string: bool,
}

#[derive(Clone, Debug)]
pub struct TextDocument {
    text: SharedString,
    language: CodeLanguage,
    rows: Vec<TextRow>,
    widest: usize,
}

impl TextDocument {
    pub fn new(text: impl Into<SharedString>, language: CodeLanguage) -> Self {
        let text = text.into();
        let rows = split_rows(&text);
        let widest = (0..rows.len())
            .max_by_key(|index| rows[*index].range.len())
            .unwrap_or(0);
        Self {
            text,
            language,
            rows,
            widest,
        }
    }

    pub fn text(&self) -> &SharedString {
        &self.text
    }

    fn row_text(&self, row: usize) -> &str {
        &self.text[self.rows[row].range.clone()]
    }

    fn selected_text(&self, rows: Range<usize>) -> &str {
        match (self.rows.get(rows.start), self.rows.get(rows.end)) {
            (Some(first), Some(last)) => &self.text[first.range.start..last.range.end],
            _ => "",
        }
    }
}

fn split_rows(text: &str) -> Vec<TextRow> {
    let mut rows = Vec::new();
    let mut start = 0;
    for (index, line) in text.split('\n').enumerate() {
        let content = line.strip_suffix('\r').unwrap_or(line);
        let mut line_number = Some(index + 1);
        let mut starts_in_string = false;
        let mut at = 0;
        loop {
            let end = row_end(content, at);
            rows.push(TextRow {
                range: start + at..start + end,
                line_number: line_number.take(),
                starts_in_string,
            });
            starts_in_string = json_ends_in_string(&content[at..end], starts_in_string);
            at = end;
            if at >= content.len() {
                break;
            }
        }
        start += line.len() + 1;
    }
    rows
}

fn row_end(line: &str, start: usize) -> usize {
    let mut end = (start + LONGEST_ROW).min(line.len());
    while !line.is_char_boundary(end) || (end < line.len() && line.as_bytes()[end - 1] == b'\\') {
        end += 1;
    }
    end
}

pub struct TextView {
    document: Arc<TextDocument>,
    scroll: UniformListScrollHandle,
    focus: FocusHandle,
    selection: Option<Selection>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Selection {
    anchor: usize,
    head: usize,
}

impl Selection {
    fn contains(self, row: usize) -> bool {
        self.first() <= row && row <= self.last()
    }

    fn first(self) -> usize {
        self.anchor.min(self.head)
    }

    fn last(self) -> usize {
        self.anchor.max(self.head)
    }
}

impl TextView {
    pub fn new(document: impl Into<Arc<TextDocument>>, cx: &mut Context<Self>) -> Self {
        Self {
            document: document.into(),
            scroll: UniformListScrollHandle::new(),
            focus: cx.focus_handle(),
            selection: None,
        }
    }

    pub fn set_document(&mut self, document: impl Into<Arc<TextDocument>>, cx: &mut Context<Self>) {
        self.document = document.into();
        self.selection = None;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    pub fn document(&self) -> &TextDocument {
        &self.document
    }

    fn select(&mut self, row: usize, extend: bool, cx: &mut Context<Self>) {
        let anchor = self
            .selection
            .filter(|_| extend)
            .map_or(row, |selection| selection.anchor);
        self.selection = Some(Selection { anchor, head: row });
        cx.notify();
    }

    fn select_all(&mut self, cx: &mut Context<Self>) {
        self.selection = Some(Selection {
            anchor: 0,
            head: self.document.rows.len() - 1,
        });
        cx.notify();
    }

    fn copy(&self, cx: &mut Context<Self>) {
        if let Some(selection) = self.selection {
            let text = self.document.selected_text(selection.first()..selection.last());
            cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let modifiers = event.keystroke.modifiers;
        let last = self.document.rows.len() - 1;
        let head = self.selection.map_or(0, |selection| selection.head);
        let target = match event.keystroke.key.as_str() {
            "c" if modifiers.secondary(cx) => return self.copy(cx),
            "a" if modifiers.secondary(cx) => return self.select_all(cx),
            "up" => head.saturating_sub(1),
            "down" => (head + 1).min(last),
            "pageup" => head.saturating_sub(PAGE),
            "pagedown" => (head + PAGE).min(last),
            "home" => 0,
            "end" => last,
            _ => return,
        };
        cx.stop_propagation();
        self.select(target, modifiers.shift, cx);
        self.scroll.scroll_to_item(target, ScrollStrategy::Nearest);
    }

    fn row(&self, row: usize, cx: &Context<Self>) -> impl IntoElement + use<> {
        let colors = cx.colors();
        let size = Theme::global(cx).code_size;
        let text = SharedString::from(self.document.row_text(row).to_owned());
        let highlights: Vec<_> = match self.document.language {
            CodeLanguage::Json => json_tokens(&text, self.document.rows[row].starts_in_string)
                .into_iter()
                .map(|(range, token)| (range, HighlightStyle::color(token.color(colors))))
                .collect(),
            CodeLanguage::Yaml | CodeLanguage::Plain => Vec::new(),
        };
        let number = self.document.rows[row]
            .line_number
            .map(|number| note(number.to_string()).color(colors.muted));
        let selected = self.selection.is_some_and(|selection| selection.contains(row));
        div()
            .id(row)
            .flex()
            .min_w_full()
            .h(px(line_height(size)))
            .line_height(px(line_height(size)))
            .pr(px(16.))
            .whitespace_nowrap()
            .font_family(fonts::MONO)
            .text_size(px(size))
            .text_color(colors.text)
            .when(selected, |line| line.bg(colors.selected))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_end()
                    .w(px(56.))
                    .pr(px(14.))
                    .children(number),
            )
            .child(StyledText::new(text).with_highlights(highlights))
            .on_click(cx.listener(move |view, event: &gpui_kit::ClickEvent, _, cx| {
                view.select(row, event.modifiers().shift, cx);
            }))
    }
}

impl Focusable for TextView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TextView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shows_focus = self.focus.is_focused(window) && window.last_input_was_keyboard();
        div()
            .id("text-view")
            .role(Role::Document)
            .relative()
            .size_full()
            .min_h_0()
            .bg(cx.colors().sunken)
            .track_focus(&self.focus.clone().tab_index(0).tab_stop(true))
            .on_key_down(cx.listener(Self::on_key))
            .child(
                uniform_list(
                    "rows",
                    self.document.rows.len(),
                    cx.processor(|view, visible: Range<usize>, _, cx| {
                        visible.map(|row| view.row(row, cx)).collect::<Vec<_>>()
                    }),
                )
                .size_full()
                .pt(px(8.))
                .pb(px(18.))
                .with_width_from_item(Some(self.document.widest))
                .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
                .track_scroll(&self.scroll),
            )
            .scrollbar(&self.scroll, gpui_kit::component::scroll::ScrollbarAxis::Both)
            .children(FocusRing::Inside.when(shows_focus, cx))
    }
}

#[cfg(test)]
#[path = "../tests/text_view.rs"]
mod tests;
