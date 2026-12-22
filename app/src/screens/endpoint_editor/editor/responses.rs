use std::rc::Rc;

use gpui_kit::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use kitten_ui::prelude::*;

use super::adding::Adding;
use super::{EndpointEditorPanel, FIRST_ROWS, Section, section_header, shared_notice};
use crate::screens::endpoint_editor::edits::{content, responses as edits};
use crate::screens::endpoint_editor::field::FieldId;
use crate::screens::endpoint_editor::model::{ContentRow, FormModel, ResponseRow, shorten};
use crate::screens::endpoint_editor::place::{Part, Place};

const MOST_CONTENT_TYPES: usize = 50;

impl EndpointEditorPanel {
    pub(super) fn responses(
        &self,
        model: &FormModel,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let columns: Rc<[Column]> = [
            Column::fixed("Status", 70.),
            Column::share("Description", 1.),
            Column::fixed("Schema", 180.),
            Column::fixed("", 48.),
        ]
        .into();
        let add = Button::new("add-response", "Add response")
            .icon(Icon::Plus)
            .on_click(cx.listener(|panel, _, window, cx| panel.start_adding(Adding::Response, window, cx)));
        let mut rows: Vec<AnyElement> = Vec::new();
        for (index, row) in model.responses.iter().take(self.shown_responses).enumerate() {
            let is_open = self.open_response.as_ref() == Some(&row.status);
            rows.push(self.response_row(index, row, is_open, &columns, cx).into_any_element());
            if is_open {
                rows.push(self.response_details(row, window, cx).into_any_element());
            }
        }
        let hidden = model.responses.len().saturating_sub(self.shown_responses);
        let more = (hidden > 0).then(|| {
            let button = Button::new("more-responses", format!("Show more ({hidden} left)"));
            let button = button.on_click(cx.listener(|panel, _, _, cx| {
                panel.shown_responses += FIRST_ROWS;
                cx.notify();
            }));
            line().p(px(10.)).line_below(cx).child(button)
        });
        let empty = model.responses.is_empty().then(|| {
            let text = note("This endpoint describes no responses yet.").color(cx.colors().muted);
            div().p(px(10.)).line_below(cx).child(text)
        });
        div()
            .flex_none()
            .child(section_header("Responses", cx).child(spacer()).child(add))
            .children(self.failure_in(Section::Responses, cx))
            .children(self.add_form(Adding::is_response, cx))
            .children(empty)
            .children(rows)
            .children(more)
    }

    fn response_row(
        &self,
        index: usize,
        row: &ResponseRow,
        is_open: bool,
        columns: &Rc<[Column]>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let shared = row
            .shared
            .as_ref()
            .map(|name| Chip::new(shorten(name)).icon(Icon::Link));
        let description = line()
            .w_full()
            .overflow_hidden()
            .child(div().min_w(px(60.)).child(code(row.description.clone()).truncate()))
            .children(shared);
        let schema = row.content.first().map(|content| {
            let others = row.content.len() - 1;
            line()
                .overflow_hidden()
                .child(self.schema_chip(("response-schema", index), &content.schema, cx))
                .children((others > 0).then(|| note(format!("+{others}")).color(cx.colors().muted)))
        });
        let removed = row.status.clone();
        let remove = IconButton::new(
            ("remove-response", index),
            Icon::Trash,
            format!("Remove the {} response", shorten(&row.status)),
        )
        .on_click(cx.listener(move |panel, _, _, cx| {
            let status = removed.clone();
            panel.act(
                Section::Responses,
                move |spec, key| edits::remove(spec, key, &status),
                cx,
            );
        }));
        let status = row.status.clone();
        TableRow::new(("response", index), columns.clone())
            .cell(line().h(px(40.)).child(StatusLabel::new(shorten(&row.status))))
            .cell(description)
            .cell(div().min_w_0().children(schema))
            .cell(remove)
            .selected(is_open)
            .on_click(cx.listener(move |panel, _, window, cx| {
                let is_open = panel.open_response.as_ref() == Some(&status);
                panel.open_response = (!is_open).then(|| status.clone());
                let fields = [FieldId::ResponseStatus, FieldId::ResponseDescription];
                panel.reopen_fields(fields, window, cx);
            }))
    }

    fn response_details(&self, row: &ResponseRow, window: &Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let body = column()
            .flex_none()
            .gap(px(12.))
            .p(px(12.))
            .line_below(cx)
            .children(row.shared.as_ref().map(|name| shared_notice(name, "response")));
        if let Some(problem) = row.problem {
            let text = format!("{problem} Fix it in the source view, or remove it.");
            return body.child(Notice::new(Icon::Warn, text));
        }
        let names = div()
            .flex()
            .flex_wrap()
            .gap(px(12.))
            .child(div().w(px(100.)).child(self.field(FieldId::ResponseStatus, window, cx)))
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.))
                    .child(self.field(FieldId::ResponseDescription, window, cx)),
            );
        let status = row.status.clone();
        let add = Button::new("add-response-type", "Add content type")
            .icon(Icon::Plus)
            .on_click(cx.listener(move |panel, _, window, cx| {
                panel.start_adding(Adding::ResponseType(status.clone()), window, cx);
            }));
        let shown = row.content.iter().take(MOST_CONTENT_TYPES).enumerate();
        let content: Vec<_> = shown
            .map(|(index, content)| self.response_content(index, &row.status, content, cx))
            .collect();
        body.child(names)
            .child(Field::new(
                "Content",
                column().children(content).child(line().child(add)),
            ))
            .children(self.add_form(Adding::is_response_type, cx))
    }

    fn response_content(&self, index: usize, status: &str, content: &ContentRow, cx: &mut Context<Self>) -> AnyElement {
        let (status, name) = (status.to_owned(), content.name.clone());
        let remove = IconButton::new(
            ("remove-content", index),
            Icon::Trash,
            format!("Remove {}", shorten(&content.name)),
        )
        .on_click(cx.listener(move |panel, _, _, cx| {
            let (part, name) = (Part::Response(status.clone()), name.clone());
            panel.act(
                Section::Responses,
                move |spec, key| content::remove_type(spec, &Place::new(key, part), &name),
                cx,
            );
        }));
        line()
            .flex_wrap()
            .child(code(shorten(&content.name)))
            .child(self.schema_chip(("content-schema", index), &content.schema, cx))
            .children(self.null_checkbox(("content-null", index), Section::Responses, &content.schema, cx))
            .child(spacer())
            .child(self.change_schema_button(("change-content", index), Section::Responses, &content.schema, cx))
            .child(remove)
            .into_any_element()
    }
}
