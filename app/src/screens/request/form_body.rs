use std::path::PathBuf;

use gpui_kit::{ClickEvent, Context, IntoElement, ParentElement, Styled, div, px};
use kitten_contract::type_label;
use kitten_spec::{MediaType, Operation};
use kitten_ui::prelude::*;
use serde_json::Value;

use super::RequestPanel;
use super::fields::{FieldId, Side};
use super::rows::table_page;
use crate::request::{BodyDraft, BodyKind, FormFieldDraft, FormValue};

impl RequestPanel {
    pub(super) fn form_body(
        &self,
        operation: &Operation,
        body: &BodyDraft,
        kind: BodyKind,
        cx: &Context<Self>,
    ) -> gpui_kit::AnyElement {
        let media = described_media(operation, body);
        let fields = body.fields.iter().take(self.row_limit).enumerate();
        let rows: Vec<_> = fields
            .filter_map(|(index, field)| self.form_row(index, field, media, cx))
            .collect();
        let more = self.show_more_button(body.fields.len(), cx);
        let add = self.add_form_field_button("add-field", "Add field", FormValue::Text(String::new()), cx);
        let add_file = (kind == BodyKind::Multipart)
            .then(|| self.add_form_field_button("add-file", "Add file", FormValue::File(PathBuf::new()), cx));
        table_page("form-fields", rows, more.into_iter().chain([add]).chain(add_file))
    }

    fn form_row(
        &self,
        index: usize,
        field: &FormFieldDraft,
        media: Option<&MediaType>,
        cx: &Context<Self>,
    ) -> Option<KeyValueRow> {
        let name = self.field(&FieldId::Form(index, Side::Name), "Field name")?;
        let id = FieldId::Form(index, Side::Value);
        let mut value = self.field(&id, format!("Value of {}", field.name))?;
        if matches!(field.value, FormValue::File(_)) {
            value = value.suffix(self.choose_file_button(id, cx));
        }
        let row = KeyValueRow::editable(("form-field", index), name, value)
            .note(self.form_note(field, media, cx))
            .enabled(field.enabled)
            .on_enable(cx.listener(move |panel, on: &bool, _, cx| {
                let on = *on;
                panel.edit(
                    |draft| {
                        if let Some(field) = draft.body.fields.get_mut(index) {
                            field.enabled = on;
                        }
                    },
                    cx,
                );
            }))
            .on_remove(cx.listener(move |panel, _: &ClickEvent, _, cx| {
                panel.edit(
                    |draft| {
                        if index < draft.body.fields.len() {
                            draft.body.fields.remove(index);
                        }
                    },
                    cx,
                );
            }));
        Some(row)
    }

    fn form_note(&self, field: &FormFieldDraft, media: Option<&MediaType>, cx: &Context<Self>) -> String {
        let spec = self.document.read(cx).spec();
        let schema = media.and_then(|media| spec.resolve(&media.pointer.child("schema")));
        let Some((at, schema)) = schema else {
            return "Not in the spec".to_owned();
        };
        let Some((_, property)) = spec.resolve(&at.child("properties").child(&field.name)) else {
            return "Not in the spec".to_owned();
        };
        let required = schema.get("required").and_then(Value::as_array);
        let is_required = required.is_some_and(|names| names.iter().any(|name| *name == field.name.as_str()));
        let kind = match &field.value {
            FormValue::File(_) => "file".to_owned(),
            FormValue::Text(_) => type_label(spec.value(), property),
        };
        let description = property.get("description").and_then(Value::as_str);
        let parts = [Some(kind.as_str()), is_required.then_some("required"), description];
        parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
    }

    fn add_form_field_button(
        &self,
        id: &'static str,
        label: &'static str,
        value: FormValue,
        cx: &Context<Self>,
    ) -> Button {
        Button::new(id, label)
            .icon(Icon::Plus)
            .on_click(cx.listener(move |panel, _: &ClickEvent, window, cx| {
                let field = FormFieldDraft {
                    name: String::new(),
                    value: value.clone(),
                    enabled: true,
                };
                let index = panel.draft(cx).map_or(0, |draft| draft.body.fields.len());
                panel.edit(|draft| draft.body.fields.push(field), cx);
                panel.row_limit = panel.row_limit.max(index + 1);
                panel.sync(window, cx);
                panel.focus_field(&FieldId::Form(index, Side::Name), window, cx);
            }))
    }

    pub(super) fn file_body(&self, body: &BodyDraft, cx: &Context<Self>) -> gpui_kit::AnyElement {
        let field = self.fields.input(&FieldId::BodyFile).map(|input| {
            let field = TextField::new(input).accessible_label("File to send").icon(Icon::File);
            Field::new("File to send", field).hint("The file is read when you send. Only its location is remembered.")
        });
        let label = if body.file.is_some() {
            "Change file"
        } else {
            "Choose file"
        };
        let choose = Button::new("choose-body-file", label)
            .icon(Icon::Folder)
            .on_click(cx.listener(|panel, _: &ClickEvent, _, cx| panel.choose_file(FieldId::BodyFile, cx)));
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .p(px(12.))
            .children(field)
            .child(line().child(choose))
            .into_any_element()
    }
}

pub(super) fn described_media<'a>(operation: &'a Operation, body: &BodyDraft) -> Option<&'a MediaType> {
    let wanted = body.content_type.as_ref()?;
    let content = &operation.request_body.as_ref()?.content;
    content.iter().find(|media| media.name == *wanted)
}
