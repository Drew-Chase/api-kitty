use gpui_kit::{Context, IntoElement, ParentElement, Styled, div, px};
use kitten_contract::type_label;
use kitten_spec::{Operation, Parameter, ParameterLocation};
use kitten_ui::prelude::*;
use serde_json::Value;

use super::RequestPanel;
use super::RequestTab;
use super::fields::{FieldId, PairList, Side, Wanted};
use super::rows::table_page;
use super::summary::{is_missing, known_values};
use crate::request::{FormValue, RequestDraft};

const GROUPS: [ParameterLocation; 3] = [
    ParameterLocation::Path,
    ParameterLocation::Query,
    ParameterLocation::Cookie,
];

pub(super) fn sent_count(draft: &RequestDraft) -> usize {
    let parameters = draft.parameters.iter();
    let described = parameters.filter(|parameter| parameter.enabled && parameter.location != ParameterLocation::Header);
    let extra = draft
        .extra_query
        .iter()
        .filter(|pair| pair.enabled && !pair.name.is_empty());
    described.count() + extra.count()
}

fn shown_parameters<'a>(
    operation: &'a Operation,
    locations: &'a [ParameterLocation],
) -> impl Iterator<Item = &'a Parameter> {
    locations.iter().flat_map(|location| {
        let parameters = operation.parameters.iter();
        parameters.filter(move |parameter| parameter.location == *location)
    })
}

impl RequestPanel {
    pub(super) fn wanted_fields(
        &self,
        tab: RequestTab,
        operation: &Operation,
        draft: &RequestDraft,
    ) -> Vec<Wanted<FieldId>> {
        match tab {
            RequestTab::Params => self.wanted_rows(operation, &GROUPS, PairList::Query, draft),
            RequestTab::Headers => self.wanted_rows(operation, &[ParameterLocation::Header], PairList::Headers, draft),
            RequestTab::Body => self.wanted_body_fields(draft),
            RequestTab::Auth => Vec::new(),
        }
    }

    fn wanted_rows(
        &self,
        operation: &Operation,
        locations: &[ParameterLocation],
        extra: PairList,
        draft: &RequestDraft,
    ) -> Vec<Wanted<FieldId>> {
        let described = shown_parameters(operation, locations).filter_map(|parameter| {
            let known = draft.parameter(parameter.location, &parameter.name)?;
            Some(Wanted {
                key: FieldId::Parameter(parameter.location, parameter.name.clone()),
                text: known.value.clone(),
                masked: known.sensitive,
            })
        });
        let described: Vec<_> = described.take(self.row_limit).collect();
        let room = self.row_limit - described.len();
        let pairs = extra.of(draft).iter().take(room).enumerate();
        let pairs = pairs.flat_map(|(index, pair)| {
            [
                plain(FieldId::Pair(extra, index, Side::Name), &pair.name),
                plain(FieldId::Pair(extra, index, Side::Value), &pair.value),
            ]
        });
        described.into_iter().chain(pairs).collect()
    }

    fn wanted_body_fields(&self, draft: &RequestDraft) -> Vec<Wanted<FieldId>> {
        let fields = draft.body.fields.iter().take(self.row_limit).enumerate();
        let fields = fields.flat_map(|(index, field)| {
            let value = match &field.value {
                FormValue::Text(text) => text.clone(),
                FormValue::File(path) => path.to_string_lossy().into_owned(),
            };
            [
                plain(FieldId::Form(index, Side::Name), &field.name),
                plain(FieldId::Form(index, Side::Value), &value),
            ]
        });
        let file = plain(FieldId::BodyFile, &FieldId::BodyFile.read(draft).unwrap_or_default());
        fields.chain([file]).collect()
    }

    pub(super) fn parameters_tab(
        &self,
        operation: &Operation,
        draft: &RequestDraft,
        cx: &Context<Self>,
    ) -> gpui_kit::AnyElement {
        let rows = self.described_rows(operation, &GROUPS, draft, cx);
        let add = self.add_pair_button("add-query", "Add query value", PairList::Query, cx);
        let total = shown_parameters(operation, &GROUPS).count() + draft.extra_query.len();
        if total == 0 {
            return EmptyState::plain()
                .message("This endpoint has no parameters in the spec.")
                .action(add)
                .into_any_element();
        }
        let extra = self.pair_rows(PairList::Query, draft, self.row_limit - rows.len(), cx);
        let buttons = self.show_more_button(total, cx).into_iter().chain([add]);
        table_page("params", rows.into_iter().chain(extra), buttons)
    }

    pub(super) fn described_rows(
        &self,
        operation: &Operation,
        locations: &[ParameterLocation],
        draft: &RequestDraft,
        cx: &Context<Self>,
    ) -> Vec<KeyValueRow> {
        let parameters: Vec<_> = shown_parameters(operation, locations).take(self.row_limit).collect();
        parameters
            .into_iter()
            .filter_map(|parameter| self.described_row(parameter, draft, cx))
            .collect()
    }

    fn described_row(&self, parameter: &Parameter, draft: &RequestDraft, cx: &Context<Self>) -> Option<KeyValueRow> {
        let known = draft.parameter(parameter.location, &parameter.name)?;
        let id = FieldId::Parameter(parameter.location, parameter.name.clone());
        let mut value = self.field(&id, format!("Value of {}", parameter.name))?;
        if known.sensitive {
            value = value.password();
        }
        if let Some(extras) = self.value_extras(parameter, is_missing(parameter, draft), cx) {
            value = value.suffix(extras);
        }
        let name = format!("{}-{}", parameter.location.key(), parameter.name);
        let row = KeyValueRow::new(gpui_kit::SharedString::from(name), parameter.name.clone(), value)
            .kind(self.kind_text(parameter, known.sensitive, cx))
            .note(parameter.description.clone().unwrap_or_default())
            .required(parameter.required)
            .enabled(known.enabled);
        if parameter.location == ParameterLocation::Path {
            return Some(row);
        }
        let (location, name) = (parameter.location, parameter.name.clone());
        Some(row.on_enable(cx.listener(move |panel, on: &bool, _, cx| {
            let on = *on;
            panel.edit(
                |draft| {
                    if let Some(parameter) = draft.parameter_mut(location, &name) {
                        parameter.enabled = on;
                    }
                },
                cx,
            );
        })))
    }

    fn kind_text(&self, parameter: &Parameter, sensitive: bool, cx: &Context<Self>) -> String {
        let kind = type_label(self.document.read(cx).spec().value(), &parameter.schema);
        let place = match parameter.location {
            ParameterLocation::Path => " in path",
            ParameterLocation::Cookie => " in cookie",
            ParameterLocation::Query | ParameterLocation::Header => "",
        };
        let kept = if sensitive { ", not kept" } else { "" };
        format!("{kind}{place}{kept}")
    }

    fn value_extras(
        &self,
        parameter: &Parameter,
        is_missing: bool,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let warning = is_missing.then(|| icon(Icon::Warn).color(cx.colors().client));
        let values = known_values(self.schema_of(parameter, cx));
        if warning.is_none() && values.is_empty() {
            return None;
        }
        let menu = (!values.is_empty()).then(|| self.value_menu(parameter, values, cx));
        Some(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(4.))
                .children(warning)
                .children(menu),
        )
    }

    fn schema_of<'a>(&self, parameter: &'a Parameter, cx: &'a Context<Self>) -> &'a Value {
        let schema = parameter.pointer.child("schema");
        let resolved = self.document.read(cx).spec().resolve(&schema);
        resolved.map_or(&parameter.schema, |(_, schema)| schema)
    }

    fn value_menu(&self, parameter: &Parameter, values: Vec<String>, cx: &Context<Self>) -> MenuButton {
        let id = FieldId::Parameter(parameter.location, parameter.name.clone());
        let items = values.into_iter().map(|value| {
            let id = id.clone();
            MenuItem::new(value.clone()).on_select(cx.listener(move |panel, _: &(), _, cx| {
                let value = value.clone();
                panel.edit(|draft| id.write(draft, value), cx);
            }))
        });
        let menu = Menu::new().items(items.collect::<Vec<_>>());
        MenuButton::icon("values", Icon::Down, format!("Values for {}", parameter.name)).menu(menu)
    }
}

fn plain(key: FieldId, text: &str) -> Wanted<FieldId> {
    Wanted {
        key,
        text: text.to_owned(),
        masked: false,
    }
}
