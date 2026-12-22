use gpui_kit::{ClickEvent, Context, IntoElement, ParentElement, Styled, div, px};
use kitten_spec::{MediaType, Operation};
use kitten_ui::{pixel::PixelStyled, prelude::*};

use super::RequestPanel;
use super::body_check::Verdict;
use super::form_body::described_media;
use super::summary::readable_name;
use crate::request::{BodyDraft, BodyKind, BodySource, RequestDraft};

const COMMON_TYPES: [&str; 5] = [
    "application/json",
    "application/x-www-form-urlencoded",
    "multipart/form-data",
    "text/plain",
    "application/octet-stream",
];
const NO_BODY: &str = "No body";

fn content_types(operation: &Operation, body: &BodyDraft) -> Vec<String> {
    let described = operation.request_body.iter().flat_map(|body| &body.content);
    let mut names: Vec<_> = described.map(|media| media.name.clone()).collect();
    if names.is_empty() {
        names.extend(COMMON_TYPES.map(str::to_owned));
    }
    if let Some(current) = &body.content_type
        && !names.contains(current)
    {
        names.push(current.clone());
    }
    names
}

impl RequestPanel {
    pub(super) fn body_tab(
        &self,
        operation: &Operation,
        draft: &RequestDraft,
        cx: &Context<Self>,
    ) -> gpui_kit::AnyElement {
        let body = &draft.body;
        let Some(content_type) = &body.content_type else {
            return self.without_body(operation, cx).into_any_element();
        };
        let kind = BodyKind::of(content_type);
        let page = match kind {
            BodyKind::Text => self.text_body(),
            BodyKind::UrlEncoded | BodyKind::Multipart => self.form_body(operation, body, kind, cx),
            BodyKind::File => self.file_body(body, cx),
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .child(self.body_toolbar(operation, body, kind, cx))
            .child(div().flex_1().min_h_0().child(page))
            .children(self.verdict(cx))
            .into_any_element()
    }

    fn without_body(&self, operation: &Operation, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (message, label) = match operation.request_body {
            Some(_) => ("The request is sent without a body.", "Add the body"),
            None => ("The spec describes no body for this endpoint.", "Add a body anyway"),
        };
        let first = content_types(operation, &BodyDraft::default()).into_iter().next();
        let add = cx.listener(move |panel, _: &ClickEvent, _, cx| panel.choose_content_type(first.clone(), cx));
        EmptyState::plain()
            .message(message)
            .action(Button::new("add-body", label).icon(Icon::Plus).on_click(add))
    }

    fn text_body(&self) -> gpui_kit::AnyElement {
        let editor = self.editor.as_ref();
        let editor = editor.map(|editor| CodeEditor::new(&editor.state).accessible_label("Request body"));
        div().size_full().children(editor).into_any_element()
    }

    fn body_toolbar(
        &self,
        operation: &Operation,
        body: &BodyDraft,
        kind: BodyKind,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let media = described_media(operation, body).filter(|_| kind != BodyKind::File);
        let examples = media.filter(|media| !media.examples.is_empty());
        let examples = examples.map(|media| self.example_menu(media, cx));
        let from_schema = media.filter(|media| media.schema.is_some());
        let from_schema = from_schema.map(|media| self.fill_from_schema_button(media, cx));
        toolbar()
            .px(px(10.))
            .line_below(cx)
            .child(self.content_type_menu(operation, body, cx))
            .children(examples)
            .child(spacer())
            .children(from_schema)
    }

    fn content_type_menu(
        &self,
        operation: &Operation,
        body: &BodyDraft,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let names = content_types(operation, body);
        let selected = names.iter().position(|name| Some(name) == body.content_type.as_ref());
        Select::new("content-type", "Content type", selected)
            .options(names.clone())
            .option(NO_BODY)
            .on_select(cx.listener(move |panel, index: &usize, _, cx| {
                panel.choose_content_type(names.get(*index).cloned(), cx);
            }))
    }

    fn example_menu(&self, media: &MediaType, cx: &Context<Self>) -> impl IntoElement + use<> {
        let names: Vec<_> = media.examples.iter().map(|(name, _)| name.clone()).collect();
        let selected = names.iter().position(|name| Some(name) == self.check.example.as_ref());
        let labels: Vec<_> = names.iter().map(|name| readable_name(name)).collect();
        let content_type = media.name.clone();
        Select::new("example", "Fill from an example", selected)
            .placeholder("Examples")
            .options(labels)
            .on_select(cx.listener(move |panel, index: &usize, _, cx| {
                if let Some(name) = names.get(*index) {
                    panel.fill_body(&content_type, BodySource::Example(name.clone()), cx);
                }
            }))
    }

    fn fill_from_schema_button(&self, media: &MediaType, cx: &Context<Self>) -> Button {
        let content_type = media.name.clone();
        Button::new("fill-from-schema", "Fill from schema")
            .icon(Icon::Braces)
            .on_click(cx.listener(move |panel, _: &ClickEvent, _, cx| {
                panel.fill_body(&content_type, BodySource::Schema, cx);
            }))
    }

    fn fill_body(&self, content_type: &str, source: BodySource, cx: &mut Context<Self>) {
        let key = self.key(cx).clone();
        self.document
            .update(cx, |document, cx| document.fill_body(&key, content_type, source, cx));
    }

    pub(super) fn choose_content_type(&mut self, wanted: Option<String>, cx: &mut Context<Self>) {
        let Some(body) = self.draft(cx).map(|draft| draft.body.clone()) else {
            return;
        };
        if body.content_type == wanted {
            return;
        }
        if let Some(current) = body.content_type.clone() {
            self.other_bodies.insert(current, body);
        }
        let Some(wanted) = wanted else {
            return self.edit(|draft| draft.body = BodyDraft::left_out(), cx);
        };
        match self.other_bodies.remove(&wanted) {
            Some(known) => self.edit(|draft| draft.body = known, cx),
            None => {
                let source = self.first_source(&wanted, cx);
                self.fill_body(&wanted, source, cx);
            }
        }
    }

    fn first_source(&self, content_type: &str, cx: &Context<Self>) -> BodySource {
        let operation = self.operation(cx);
        let content = operation.and_then(|operation| operation.request_body.as_ref());
        let media = content.and_then(|body| body.content.iter().find(|media| media.name == content_type));
        let example = media.and_then(|media| media.examples.first());
        example.map_or(BodySource::Schema, |(name, _)| BodySource::Example(name.clone()))
    }

    fn verdict(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let colors = cx.colors();
        let (mark, color, title, details) = match self.check.verdict.clone()? {
            Verdict::Matches(name) => (Icon::Check, colors.ok, format!("Matches {name}"), Vec::new()),
            Verdict::Differs { title, details } => (Icon::Warn, colors.client, title, details),
            Verdict::NotJson(message) => (Icon::Warn, colors.server, message, Vec::new()),
        };
        let muted = colors.muted;
        let details = details.into_iter().map(|detail| note(detail).truncate().color(muted));
        let text = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(note(title).truncate())
            .children(details);
        Some(
            div()
                .flex()
                .flex_none()
                .gap(px(8.))
                .px(px(10.))
                .py(px(8.))
                .line_above(cx)
                .child(div().pt(px(2.)).child(icon(mark).color(color)))
                .child(text),
        )
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/request/body.rs"]
mod tests;
