use std::ops::Range;

use gpui_kit::{
    AnyElement, App, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, StatefulInteractiveElement,
    Styled, Window, div, prelude::FluentBuilder, px,
};
use kitten_spec::Operation;
use kitten_ui::{
    pixel::{FocusRing, unsaved_marker},
    prelude::*,
};

use super::{ExplorerPanel, HEADER_GAP, ROW_HEIGHT, tree::Item};
use crate::state::OperationKey;

impl ExplorerPanel {
    pub(super) fn rows(
        &mut self,
        visible: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let shows_focus = self.focus.contains_focused(window, cx) && window.last_input_was_keyboard();
        let cursor = self.cursor_position();
        visible
            .filter_map(|position| {
                let is_cursor = cursor == Some(position);
                let row = self.row(position, is_cursor, cx)?;
                let ring = FocusRing::Inside.when(is_cursor && shows_focus, cx);
                let on_right_click = cx.listener(move |panel, _, window, cx| {
                    panel.focus.focus(window, cx);
                    panel.move_cursor(position, cx);
                });
                Some(
                    div()
                        .relative()
                        .w_full()
                        .on_mouse_down(MouseButton::Right, on_right_click)
                        .child(row)
                        .children(ring)
                        .into_any_element(),
                )
            })
            .collect()
    }

    fn row(&self, position: usize, is_cursor: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let outline = &self.snapshot.as_ref()?.outline;
        let click = cx.listener(move |panel, _, window, cx| {
            panel.focus.focus(window, cx);
            panel.activate(position, cx);
        });
        Some(match self.items.get(position)? {
            Item::Header {
                section,
                count,
                open,
                follows_rows,
            } => {
                let row = BranchRow::new(("section", position), section.title().to_owned(), *open)
                    .count(*count)
                    .tab_stop(false)
                    .on_toggle(click);
                div()
                    .w_full()
                    .when(*follows_rows, |header| header.pt(px(HEADER_GAP)))
                    .child(row)
                    .into_any_element()
            }
            Item::Operation { index, .. } => {
                let operation = outline.operations.get(*index)?;
                self.operation_row(position, operation, is_cursor, cx)
                    .on_click(click)
                    .into_any_element()
            }
            Item::Schema { index, .. } => {
                let name = &outline.schemas.get(*index)?.name;
                let selected = self.document.as_ref()?.read(cx).selected_schema() == Some(name);
                named_row(position, name, is_cursor)
                    .selected(selected)
                    .on_click(click)
                    .into_any_element()
            }
            Item::Scheme { index, .. } => {
                let name = &outline.security_schemes.get(*index)?.name;
                named_row(position, name, is_cursor).on_click(click).into_any_element()
            }
        })
    }

    fn operation_row(&self, position: usize, operation: &Operation, is_cursor: bool, cx: &App) -> Row {
        let key = OperationKey::of(operation);
        let is_unsaved = self.unsaved.contains(&key);
        let method = operation.method.to_string();
        let mut spoken = format!("{method} {}", operation.path);
        for part in [
            operation.summary.as_deref(),
            operation.deprecated.then_some("deprecated"),
            is_unsaved.then_some("unsaved"),
        ]
        .into_iter()
        .flatten()
        {
            spoken.push_str(", ");
            spoken.push_str(part);
        }
        let row = Row::tree(("operation", position), 1)
            .accessible_label(spoken)
            .tab_stop(false)
            .highlighted(is_cursor)
            .selected(self.active_operation(cx).as_ref() == Some(&key))
            .child(MethodLabel::new(&method).in_column())
            .child(path_text(position, operation, cx));
        if is_unsaved {
            row.trailing(unsaved_marker(cx))
        } else {
            row
        }
    }
}

fn named_row(position: usize, name: &str, is_cursor: bool) -> Row {
    Row::tree(("named", position), 1)
        .accessible_label(name.to_owned())
        .tab_stop(false)
        .highlighted(is_cursor)
        .child(code(name.to_owned()).truncate())
}

fn path_text(position: usize, operation: &Operation, cx: &App) -> impl IntoElement + use<> {
    let text = code(operation.path.clone()).truncate();
    let summary = operation.summary.clone().unwrap_or_default();
    let tip = match operation.deprecated {
        true => format!("Deprecated. {} {summary}", operation.path),
        false => format!("{} {summary}", operation.path),
    };
    div()
        .id(("path", position))
        .flex_1()
        .min_w_0()
        .h(px(ROW_HEIGHT))
        .flex()
        .items_center()
        .tooltip(tooltip(tip.trim_end().to_owned()))
        .when(operation.deprecated, |path| {
            path.line_through().text_color(cx.colors().muted)
        })
        .child(div().w_full().min_w_0().child(text))
}
