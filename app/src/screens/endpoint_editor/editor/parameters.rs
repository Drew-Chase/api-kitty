use std::rc::Rc;

use gpui_kit::{AnyElement, Context, IntoElement, ParentElement, Styled, Window, div, px};
use kitten_spec::ParameterLocation;
use kitten_ui::prelude::*;

use super::adding::{Adding, LOCATIONS};
use super::{EndpointEditorPanel, FIRST_ROWS, Section, section_header, shared_notice};
use crate::screens::endpoint_editor::edits::parameters as edits;
use crate::screens::endpoint_editor::edits::text::write_flag;
use crate::screens::endpoint_editor::field::FieldId;
use crate::screens::endpoint_editor::model::{FormModel, ParameterRow, shorten};
use crate::screens::endpoint_editor::place::{Level, Part, Place};

impl EndpointEditorPanel {
    pub(super) fn parameters(
        &self,
        model: &FormModel,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let columns: Rc<[Column]> = [
            Column::share("Name", 1.),
            Column::fixed("In", 72.),
            Column::fixed("Type", 104.),
            Column::fixed("Required", 104.),
            Column::fixed("Example", 118.),
        ]
        .into();
        let add = Button::new("add-parameter", "Add parameter")
            .icon(Icon::Plus)
            .on_click(cx.listener(|panel, _, window, cx| panel.start_adding(Adding::Parameter, window, cx)));
        let shown = model.parameters.iter().take(self.shown_parameters).enumerate();
        let mut rows: Vec<AnyElement> = Vec::new();
        for (index, row) in shown {
            let is_open = self
                .open_parameter
                .as_ref()
                .is_some_and(|id| id.is_same_parameter(&row.id));
            rows.push(self.parameter_row(index, row, is_open, &columns, cx).into_any_element());
            if is_open {
                rows.push(self.parameter_details(row, model, window, cx).into_any_element());
            }
        }
        let hidden = model.parameters.len().saturating_sub(self.shown_parameters);
        let more = (hidden > 0).then(|| {
            let button = Button::new("more-parameters", format!("Show more ({hidden} left)"));
            let button = button.on_click(cx.listener(|panel, _, _, cx| {
                panel.shown_parameters += FIRST_ROWS;
                cx.notify();
            }));
            line().p(px(10.)).line_below(cx).child(button)
        });
        let empty = model.parameters.is_empty().then(|| {
            let text = note("This endpoint has no parameters.").color(cx.colors().muted);
            div().p(px(10.)).line_below(cx).child(text)
        });
        div()
            .flex_none()
            .child(section_header("Parameters", cx).child(spacer()).child(add))
            .children(self.failure_in(Section::Parameters, cx))
            .children(self.add_form(Adding::is_parameter, cx))
            .children((!model.parameters.is_empty()).then(|| TableHeader::new(columns.clone())))
            .children(empty)
            .children(rows)
            .children(more)
    }

    fn parameter_row(
        &self,
        index: usize,
        row: &ParameterRow,
        is_open: bool,
        columns: &Rc<[Column]>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = cx.colors();
        let title = match row.id.name.is_empty() {
            true => code("Unreadable parameter").color(colors.server),
            false => code(shorten(&row.id.name)),
        };
        let origin = match (&row.shared, row.id.level) {
            (Some(name), _) => Some(Chip::new(shorten(name)).icon(Icon::Link)),
            (None, Level::Path) => Some(Chip::new("all methods")),
            (None, Level::Endpoint) => None,
        };
        let name = line()
            .w_full()
            .overflow_hidden()
            .child(div().min_w(px(60.)).child(title.truncate()))
            .children(origin);
        let id = row.id.clone();
        TableRow::new(("parameter", index), columns.clone())
            .cell(name)
            .cell(code(shorten(&row.id.location)).truncate())
            .cell(code(row.schema.label.clone()).truncate().color(colors.syn_key))
            .cell(self.required_cell(index, row, cx))
            .cell(code(row.example.clone()).truncate().color(colors.muted))
            .selected(is_open)
            .on_click(cx.listener(move |panel, _, window, cx| {
                let is_open = panel
                    .open_parameter
                    .as_ref()
                    .is_some_and(|open| open.is_same_parameter(&id));
                panel.open_parameter = (!is_open).then(|| id.clone());
                let fields = [FieldId::ParameterName, FieldId::ParameterDescription];
                panel.reopen_fields(fields, window, cx);
            }))
    }

    fn required_cell(&self, index: usize, row: &ParameterRow, cx: &mut Context<Self>) -> AnyElement {
        if row.id.location == "path" {
            let text = note("always").color(cx.colors().muted);
            return line().child(icon(Icon::Lock)).child(text).into_any_element();
        }
        let id = row.id.clone();
        Checkbox::new(("required", index), row.required)
            .accessible_label(format!("{} is required", shorten(&row.id.name)))
            .disabled(row.problem.is_some())
            .on_change(cx.listener(move |panel, on: &bool, _, cx| {
                let (id, on) = (id.clone(), *on);
                panel.act(
                    Section::Parameters,
                    move |spec, key| write_flag(spec, &Place::new(key, Part::Parameter(id)), "required", on),
                    cx,
                );
            }))
            .into_any_element()
    }

    fn parameter_details(
        &self,
        row: &ParameterRow,
        model: &FormModel,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let shared = row.shared.as_ref().map(|name| shared_notice(name, "parameter"));
        let from_path = (row.id.level == Level::Path).then(|| {
            let text = format!(
                "This parameter belongs to {}. Changes here apply to every method of that path.",
                shorten(&model.key.path)
            );
            Notice::new(Icon::Folder, text)
        });
        let removed = row.id.clone();
        let remove = Button::new("remove-parameter", "Remove parameter")
            .danger()
            .icon(Icon::Trash)
            .on_click(cx.listener(move |panel, _, _, cx| {
                let id = removed.clone();
                panel.act(Section::Parameters, move |spec, key| edits::remove(spec, key, &id), cx);
            }));
        let body = column()
            .flex_none()
            .gap(px(12.))
            .p(px(12.))
            .line_below(cx)
            .children(shared)
            .children(from_path);
        if let Some(problem) = row.problem {
            let text = format!("{problem} Fix it in the source view, or remove it.");
            return body.child(Notice::new(Icon::Warn, text)).child(line().child(remove));
        }
        let name = div()
            .flex_1()
            .min_w(px(180.))
            .child(self.field(FieldId::ParameterName, window, cx));
        let schema = line()
            .flex_wrap()
            .child(self.schema_chip("parameter-schema", &row.schema, cx))
            .child(self.change_schema_button("change-type", Section::Parameters, &row.schema, cx))
            .children(self.null_checkbox("parameter-null", Section::Parameters, &row.schema, cx));
        body.child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(12.))
                .child(name)
                .child(Field::new("In", self.location_select(row, cx))),
        )
        .child(self.field(FieldId::ParameterDescription, window, cx))
        .child(Field::new("Type", schema))
        .child(line().child(remove))
    }

    fn location_select(&self, row: &ParameterRow, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let current = LOCATIONS.iter().position(|location| location.key() == row.id.location);
        let id = row.id.clone();
        Select::new("location", "In", current)
            .options(LOCATIONS.map(ParameterLocation::key))
            .width(px(120.))
            .on_select(cx.listener(move |panel, index: &usize, _, cx| {
                let (id, location) = (id.clone(), LOCATIONS[*index].key());
                panel.act(
                    Section::Parameters,
                    move |spec, key| edits::set_location(spec, key, &id, location),
                    cx,
                );
            }))
    }
}
