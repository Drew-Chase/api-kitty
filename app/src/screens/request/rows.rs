use gpui_kit::{ClickEvent, Context, ElementId, IntoElement, ParentElement, Styled, div, px};
use kitten_ui::prelude::*;

use super::fields::{FieldId, PairList, Side};
use super::{ROWS_AT_ONCE, RequestPanel};
use crate::request::{FieldDraft, RequestDraft};

impl PairList {
    fn key(self) -> &'static str {
        match self {
            Self::Query => "query",
            Self::Headers => "header",
        }
    }

    fn name_label(self) -> &'static str {
        match self {
            Self::Query => "Query name",
            Self::Headers => "Header name",
        }
    }
}

impl RequestPanel {
    pub(super) fn field(&self, id: &FieldId, label: impl Into<gpui_kit::SharedString>) -> Option<TextField> {
        let input = self.fields.input(id)?;
        Some(TextField::new(input).bare().accessible_label(label))
    }

    pub(super) fn pair_rows(
        &self,
        list: PairList,
        draft: &RequestDraft,
        room: usize,
        cx: &Context<Self>,
    ) -> Vec<KeyValueRow> {
        let pairs = list.of(draft).iter().take(room).enumerate();
        pairs
            .filter_map(|(index, pair)| self.pair_row(list, index, pair, cx))
            .collect()
    }

    fn pair_row(&self, list: PairList, index: usize, pair: &FieldDraft, cx: &Context<Self>) -> Option<KeyValueRow> {
        let name = self.field(&FieldId::Pair(list, index, Side::Name), list.name_label())?;
        let value = self.field(
            &FieldId::Pair(list, index, Side::Value),
            format!("Value of {}", pair.name),
        )?;
        let row = KeyValueRow::editable((list.key(), index), name, value)
            .note("Not in the spec")
            .enabled(pair.enabled)
            .on_enable(cx.listener(move |panel, on: &bool, _, cx| {
                let on = *on;
                panel.edit(
                    |draft| {
                        if let Some(pair) = list.of_mut(draft).get_mut(index) {
                            pair.enabled = on;
                        }
                    },
                    cx,
                );
            }))
            .on_remove(cx.listener(move |panel, _: &ClickEvent, _, cx| {
                panel.edit(
                    |draft| {
                        if index < list.of(draft).len() {
                            list.of_mut(draft).remove(index);
                        }
                    },
                    cx,
                );
            }));
        Some(row)
    }

    pub(super) fn add_pair_button(
        &self,
        id: &'static str,
        label: &'static str,
        list: PairList,
        cx: &Context<Self>,
    ) -> Button {
        Button::new(id, label)
            .icon(Icon::Plus)
            .on_click(cx.listener(move |panel, _: &ClickEvent, window, cx| {
                let index = panel.draft(cx).map_or(0, |draft| list.of(draft).len());
                panel.edit(|draft| list.of_mut(draft).push(FieldDraft::new("", "")), cx);
                panel.row_limit = panel.row_limit.max(index + ROWS_AT_ONCE);
                panel.sync(window, cx);
                panel.focus_field(&FieldId::Pair(list, index, Side::Name), window, cx);
            }))
    }

    pub(super) fn show_more_button(&self, total: usize, cx: &Context<Self>) -> Option<Button> {
        let hidden = total.checked_sub(self.row_limit).filter(|hidden| *hidden > 0)?;
        let next = hidden.min(ROWS_AT_ONCE);
        let button = Button::new("show-more", format!("Show {next} more"));
        Some(button.on_click(cx.listener(|panel, _: &ClickEvent, window, cx| {
            panel.row_limit += ROWS_AT_ONCE;
            panel.sync(window, cx);
            cx.notify();
        })))
    }
}

pub(super) fn table_page(
    id: impl Into<ElementId>,
    rows: impl IntoIterator<Item = impl IntoElement>,
    buttons: impl IntoIterator<Item = Button>,
) -> gpui_kit::AnyElement {
    kitten_ui::scroll::vertical(id)
        .size_full()
        .child(
            div()
                .flex()
                .flex_col()
                .w_full()
                .child(KeyValueHeader)
                .children(rows)
                .child(line().flex_none().p(px(10.)).children(buttons)),
        )
        .into_any_element()
}
