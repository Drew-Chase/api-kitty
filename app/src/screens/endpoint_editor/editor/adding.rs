use gpui_kit::{
    AnyElement, App, Context, Entity, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Styled,
    Subscription, Window,
    component::input::{InputEvent, InputState},
    div, px,
};
use kitten_spec::{Document, ParameterLocation};
use kitten_ui::{prelude::*, text_field::text_state};
use serde_json::json;

use super::EndpointEditorPanel;
use crate::screens::endpoint_editor::edits::content::{self, DEFAULT_CONTENT_TYPE};
use crate::screens::endpoint_editor::edits::parameters::{self, NewParameter};
use crate::screens::endpoint_editor::edits::{EditResult, failure_of, responses, tags};
use crate::screens::endpoint_editor::place::{Level, Part, Place};
use crate::screens::endpoint_editor::schema::SchemaChoice;
use crate::state::OperationKey;

pub(super) const LOCATIONS: [ParameterLocation; 4] = [
    ParameterLocation::Query,
    ParameterLocation::Path,
    ParameterLocation::Header,
    ParameterLocation::Cookie,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Adding {
    Tag,
    Parameter,
    Response,
    BodyType,
    ResponseType(String),
}

impl Adding {
    pub(super) fn is_tag(&self) -> bool {
        *self == Self::Tag
    }

    pub(super) fn is_parameter(&self) -> bool {
        *self == Self::Parameter
    }

    pub(super) fn is_response(&self) -> bool {
        *self == Self::Response
    }

    pub(super) fn is_body_type(&self) -> bool {
        *self == Self::BodyType
    }

    pub(super) fn is_response_type(&self) -> bool {
        matches!(self, Self::ResponseType(_))
    }

    fn name_label(&self) -> &'static str {
        match self {
            Self::Tag => "Tag",
            Self::Parameter => "Name",
            Self::Response => "Status",
            Self::BodyType | Self::ResponseType(_) => "Content type",
        }
    }

    fn placeholder(&self) -> &'static str {
        match self {
            Self::Tag => "visits",
            Self::Parameter => "limit",
            Self::Response => "404",
            Self::BodyType | Self::ResponseType(_) => DEFAULT_CONTENT_TYPE,
        }
    }

    fn missing(&self) -> &'static str {
        match self {
            Self::Tag => "Write a name for the tag.",
            Self::Parameter => "A parameter needs a name.",
            Self::Response => "A response needs a status, such as 200.",
            Self::BodyType | Self::ResponseType(_) => "Write a content type, such as application/json.",
        }
    }
}

pub(super) struct AddForm {
    kind: Adding,
    name: Entity<InputState>,
    description: Entity<InputState>,
    location: usize,
    kind_of_value: usize,
    level: Level,
    error: Option<String>,
    is_sending: bool,
    _events: [Subscription; 2],
}

impl AddForm {
    fn lacks_description(&self, cx: &App) -> bool {
        let is_empty = |state: &Entity<InputState>| state.read(cx).value().trim().is_empty();
        self.kind.is_response() && !is_empty(&self.name) && is_empty(&self.description)
    }
}

#[derive(Clone, Debug)]
struct Filled {
    kind: Adding,
    name: String,
    description: String,
    location: &'static str,
    value_type: &'static str,
    level: Level,
}

impl Filled {
    fn write(self, spec: &mut Document, key: &OperationKey) -> EditResult {
        match self.kind {
            Adding::Tag => tags::add(spec, key, &self.name),
            Adding::Parameter => {
                let parameter = NewParameter {
                    level: self.level,
                    name: self.name,
                    location: self.location.to_owned(),
                    schema: json!({ "type": self.value_type }),
                };
                parameters::add(spec, key, parameter)
            }
            Adding::Response => responses::add(spec, key, &self.name, &self.description),
            Adding::BodyType => content::add_type(spec, &Place::new(key, Part::Body), &self.name),
            Adding::ResponseType(status) => {
                content::add_type(spec, &Place::new(key, Part::Response(status)), &self.name)
            }
        }
    }
}

impl EndpointEditorPanel {
    pub(super) fn start_adding(&mut self, kind: Adding, window: &mut Window, cx: &mut Context<Self>) {
        let name = text_state("", kind.placeholder(), window, cx);
        let description = text_state("", "What this response means", window, cx);
        let events = [&name, &description].map(|state| {
            cx.subscribe_in(state, window, |panel, _, event: &InputEvent, _, cx| match event {
                InputEvent::PressEnter { .. } => panel.finish_adding(cx),
                InputEvent::Change => {
                    if let Some(form) = &mut panel.adding {
                        form.error = None;
                        cx.notify();
                    }
                }
                _ => {}
            })
        });
        let to_focus = name.clone();
        window.defer(cx, move |window, cx| {
            to_focus.update(cx, |state, cx| state.focus(window, cx));
        });
        self.adding = Some(AddForm {
            kind,
            name,
            description,
            location: 0,
            kind_of_value: 0,
            level: Level::Endpoint,
            error: None,
            is_sending: false,
            _events: events,
        });
        cx.notify();
    }

    fn finish_adding(&mut self, cx: &mut Context<Self>) {
        let Some(form) = self.adding.as_mut().filter(|form| !form.is_sending) else {
            return;
        };
        cx.notify();
        let name = form.name.read(cx).value().trim().to_owned();
        let description = form.description.read(cx).value().trim().to_owned();
        if name.is_empty() {
            form.error = Some(form.kind.missing().to_owned());
            return;
        }
        if form.lacks_description(cx) {
            form.error = Some("A response needs a description.".to_owned());
            return;
        }
        let value_type = match &SchemaChoice::TYPES[form.kind_of_value.min(SchemaChoice::TYPES.len() - 1)] {
            SchemaChoice::Type(name) => name,
            SchemaChoice::Named(_) => "string",
        };
        let filled = Filled {
            kind: form.kind.clone(),
            name,
            description,
            location: LOCATIONS[form.location.min(LOCATIONS.len() - 1)].key(),
            value_type,
            level: form.level,
        };
        form.is_sending = true;
        let Some(key) = self.key.clone() else { return };
        let added_type = filled.kind.is_body_type().then(|| filled.name.clone());
        let written = self.write(move |spec| filled.write(spec, &key), cx);
        let epoch = self.epoch;
        cx.spawn(async move |panel, cx| {
            let failure = failure_of(written.await);
            let _ = panel.update(cx, |panel, cx| {
                if panel.epoch == epoch {
                    panel.show_added(failure, added_type, cx);
                }
            });
        })
        .detach();
    }

    fn show_added(&mut self, failure: Option<String>, added_type: Option<String>, cx: &mut Context<Self>) {
        cx.notify();
        match (failure, &mut self.adding) {
            (None, _) => {
                self.adding = None;
                self.body_type = added_type.or(self.body_type.take());
            }
            (failure, Some(form)) => {
                form.error = failure;
                form.is_sending = false;
            }
            (Some(_), None) => {}
        }
    }

    fn cancel_adding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.adding = None;
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn add_form(&self, belongs: fn(&Adding) -> bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let form = self.adding.as_ref().filter(|form| belongs(&form.kind))?;
        let lacks_description = form.lacks_description(cx);
        let name = TextField::new(&form.name)
            .accessible_label(form.kind.name_label())
            .invalid(form.error.is_some() && !lacks_description);
        let mut fields = div().flex().flex_wrap().items_end().gap(px(8.)).child(
            div()
                .flex_1()
                .min_w(px(140.))
                .child(Field::new(form.kind.name_label(), name)),
        );
        if form.kind.is_parameter() {
            fields = fields.children(self.parameter_choices(form, cx));
        }
        if form.kind.is_response() {
            let description = TextField::new(&form.description)
                .accessible_label("Description")
                .invalid(form.error.is_some() && lacks_description);
            fields = fields.child(
                div()
                    .flex_1()
                    .min_w(px(200.))
                    .child(Field::new("Description", description)),
            );
        }
        let buttons = line()
            .child(
                Button::new("add-now", "Add")
                    .disabled(form.is_sending)
                    .on_click(cx.listener(|panel, _, _, cx| panel.finish_adding(cx))),
            )
            .child(
                Button::new("cancel-adding", "Cancel")
                    .on_click(cx.listener(|panel, _, window, cx| panel.cancel_adding(window, cx))),
            );
        let error = form
            .error
            .clone()
            .map(|error| note(error).wrap().color(cx.colors().server));
        let form = column()
            .id("add-form")
            .flex_none()
            .p(px(12.))
            .line_below(cx)
            .on_key_down(cx.listener(|panel, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    panel.cancel_adding(window, cx);
                }
            }))
            .child(fields.child(buttons))
            .children(error);
        Some(form.into_any_element())
    }

    fn parameter_choices(&self, form: &AddForm, cx: &mut Context<Self>) -> [AnyElement; 3] {
        let location = Select::new("new-location", "In", Some(form.location))
            .options(LOCATIONS.map(ParameterLocation::key))
            .width(px(100.))
            .on_select(cx.listener(|panel, index: &usize, _, cx| {
                panel.change_form(|form| form.location = *index, cx);
            }));
        let value_type = Select::new("new-type", "Type", Some(form.kind_of_value))
            .options(SchemaChoice::TYPES.iter().map(|choice| choice.name().to_owned()))
            .width(px(110.))
            .on_select(cx.listener(|panel, index: &usize, _, cx| {
                panel.change_form(|form| form.kind_of_value = *index, cx);
            }));
        let level = Select::new("new-level", "Used by", Some(usize::from(form.level == Level::Path)))
            .options(["This endpoint", "Every method here"])
            .width(px(180.))
            .on_select(cx.listener(|panel, index: &usize, _, cx| {
                let level = if *index == 0 { Level::Endpoint } else { Level::Path };
                panel.change_form(|form| form.level = level, cx);
            }));
        [
            Field::new("In", location).into_any_element(),
            Field::new("Type", value_type).into_any_element(),
            Field::new("Used by", level).into_any_element(),
        ]
    }

    fn change_form(&mut self, change: impl FnOnce(&mut AddForm), cx: &mut Context<Self>) {
        if let Some(form) = &mut self.adding {
            change(form);
            form.error = None;
            cx.notify();
        }
    }
}
