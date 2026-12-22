use gpui_kit::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, Styled, Window,
    div, prelude::FluentBuilder, px,
};
use kitten_ui::prelude::*;
use serde_json::Value;

use super::fields::{DEFAULT, DESCRIPTION, FORMAT, FieldTarget, fields_for, flags_for, unhandled_keywords};
use super::{DetailsForm, FormEvent};
use crate::screens::schema_editor::edit::NewType;
use crate::screens::schema_editor::model::clip;
use crate::screens::schema_editor::model::kind::{
    Kind, Schema, Shape, combinations, has_flag, is_nullable, kind_of, value_types,
};
use crate::screens::schema_editor::model::label::type_label;
use crate::screens::schema_editor::model::link::{linked_schema, short_name};
use crate::screens::schema_editor::model::tree::property_name;
use crate::screens::schema_editor::model::value::text_of;

const MOST_VALUES: usize = 60;
const MOST_PARTS: usize = 30;
const MOST_KEYWORDS: usize = 12;
const LINK_OPTION: &str = "Link to a schema";
const STRING_FORMATS: [&str; 8] = [
    "date-time",
    "date",
    "time",
    "email",
    "uri",
    "uuid",
    "password",
    "binary",
];

impl Render for DetailsForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match Shape::of(self.schema()) {
            Shape::Link(reference) => self.link(reference, window, cx),
            Shape::Described(schema) => self.described(schema, window, cx),
            Shape::Fixed(true) => vec![self.elsewhere("This schema is \"true\", so it accepts any value.", cx)],
            Shape::Fixed(false) => vec![self.elsewhere("This schema is \"false\", so it accepts no value.", cx)],
            Shape::Unreadable => vec![self.elsewhere("This isn't written as a schema.", cx)],
        };
        section(self.title(), cx)
            .gap(px(14.))
            .on_key_down(cx.listener(Self::on_key))
            .children(content)
    }
}

impl DetailsForm {
    fn title(&self) -> String {
        if let Some(name) = self.own_name() {
            return clip(name);
        }
        let parent = self.subject.parent().unwrap_or_default();
        let owner = property_name(&parent).or(parent.last()).unwrap_or_default();
        clip(&format!("{owner} items"))
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key != "escape" {
            return;
        }
        if self.new_value.take().is_some() {
            cx.stop_propagation();
        }
        let edited = self.fields.iter().position(|field| field.is_edited(cx));
        if let Some(index) = edited {
            cx.stop_propagation();
            let value = self.value_of(self.fields[index].info.target);
            self.fields[index].show(value, window, cx);
        }
        cx.notify();
    }

    fn elsewhere(&self, text: &str, cx: &Context<Self>) -> AnyElement {
        Notice::new(Icon::Code, format!("{text} Edit it in the source view."))
            .trailing(self.source_button("source", cx))
            .into_any_element()
    }

    fn source_button(&self, id: &'static str, cx: &Context<Self>) -> Button {
        Button::new(id, "Show in source").on_click(cx.listener(|form, _, _, cx| form.reveal(cx)))
    }

    fn reveal(&self, cx: &mut Context<Self>) {
        let subject = self.subject.clone();
        self.document.update(cx, |document, cx| document.reveal(subject, cx));
    }

    fn link(&self, reference: &str, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
        let name = linked_schema(reference).filter(|name| self.snapshot.outline.schema(name).is_some());
        let target = match name {
            Some(name) => Button::new("open-link", format!("Open {}", clip(&name)))
                .icon(Icon::Link)
                .on_click(cx.listener(move |_, _, _, cx| cx.emit(FormEvent::OpenSchema(name.clone()))))
                .into_any_element(),
            None => note(clip(&format!("{reference} can't be opened here")))
                .wrap()
                .color(cx.colors().muted)
                .into_any_element(),
        };
        let buttons = line().flex_wrap().child(target).child(self.change_link_button(cx));
        let keywords = self.schema().as_object();
        vec![
            pair(
                self.type_field(None, Some(short_name(reference)), cx),
                Field::new("Shared schema", buttons).into_any_element(),
            ),
            self.field_grid(&[], window, cx),
            keywords.map_or_else(|| div().into_any_element(), |schema| self.unhandled(schema, cx)),
        ]
    }

    fn change_link_button(&self, cx: &Context<Self>) -> Button {
        Button::new("change-link", "Change link")
            .disabled(!self.is_editable())
            .on_click(cx.listener(|form, _, _, cx| cx.emit(FormEvent::ChooseLink(form.subject.clone()))))
    }

    fn described(&self, schema: &Schema, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
        let kind = kind_of(schema);
        let mut content = Vec::new();
        let is_combined = combinations(schema).next().is_some();
        content.extend(
            combinations(schema).map(|(combination, members)| self.combination(combination.title(), members, cx)),
        );
        if kind.is_some() || !is_combined {
            let label = kind.is_none().then(|| unusual_type(schema));
            let type_field = self.type_field(kind, label, cx);
            content.push(match self.second_field(schema, kind, window, cx) {
                Some(second) => pair(type_field, second),
                None => pair(type_field, div()),
            });
        }
        if schema.contains_key("enum") || matches!(kind, Some(Kind::String | Kind::Integer | Kind::Number)) {
            content.push(self.allowed_values(schema, cx));
        }
        content.push(self.field_grid(&[DEFAULT], window, cx));
        content.push(self.flags(schema, cx));
        content.push(self.unhandled(schema, cx));
        content
    }

    fn type_field(&self, kind: Option<Kind>, other: Option<String>, cx: &Context<Self>) -> AnyElement {
        let has_other = other.is_some();
        let offset = usize::from(has_other);
        let selected = match kind {
            Some(kind) => Kind::ALL
                .iter()
                .position(|known| *known == kind)
                .map(|index| index + offset),
            None => has_other.then_some(0),
        };
        let select = Select::new("type", "Type", selected)
            .options(other.map(|label| SelectOption::new(clip(&label))))
            .options(Kind::ALL.map(Kind::name))
            .option(LINK_OPTION)
            .disabled(!self.is_editable())
            .on_select(cx.listener(move |form, index: &usize, _, cx| {
                let Some(index) = index.checked_sub(offset) else { return };
                match Kind::ALL.get(index) {
                    Some(kind) => form.choose_type(NewType::Kind(*kind), cx),
                    None => cx.emit(FormEvent::ChooseLink(form.subject.clone())),
                }
            }));
        Field::new("Type", line().child(select)).into_any_element()
    }

    fn second_field(
        &self,
        schema: &Schema,
        kind: Option<Kind>,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        if kind == Some(Kind::Array) {
            return Some(self.items_field(schema, cx));
        }
        if kind == Some(Kind::Boolean) {
            let choices = vec![Value::Bool(true), Value::Bool(false)];
            return Some(self.default_choice(schema, choices, cx));
        }
        if let Some(Value::Array(values)) = schema.get("enum") {
            let values = values.iter().take(MOST_VALUES).cloned().collect();
            return Some(self.default_choice(schema, values, cx));
        }
        let target = FieldTarget::Keyword(DEFAULT);
        let field = self.fields.iter().find(|field| field.info.target == target)?;
        Some(field.element(self.is_editable(), window, cx))
    }

    fn default_choice(&self, schema: &Schema, mut choices: Vec<Value>, cx: &Context<Self>) -> AnyElement {
        let current = schema.get(DEFAULT);
        if let Some(current) = current.filter(|current| !choices.contains(current)) {
            choices.push(current.clone());
        }
        let position = current.and_then(|current| choices.iter().position(|choice| choice == current));
        let labels: Vec<_> = choices.iter().map(|value| clip(&text_of(value))).collect();
        let select = Select::new("default", "Default", Some(position.map_or(0, |index| index + 1)))
            .option("No default")
            .options(labels)
            .disabled(!self.is_editable())
            .on_select(cx.listener(move |form, index: &usize, _, cx| {
                let value = index.checked_sub(1).and_then(|index| choices.get(index));
                form.choose_value(DEFAULT, value.cloned(), cx);
            }));
        Field::new("Default", line().child(select)).into_any_element()
    }

    fn items_field(&self, schema: &Schema, cx: &Context<Self>) -> AnyElement {
        let content = match schema.get("items") {
            Some(items) => {
                line()
                    .child(code(type_label(items)))
                    .child(
                        Button::new("edit-items", "Edit items").on_click(cx.listener(|form, _, _, cx| {
                            cx.emit(FormEvent::EditPart(form.subject.child("items")));
                        })),
                    )
            }
            None => line().child(code("Anything").color(cx.colors().muted)).child(
                Button::new("set-items", "Set item type")
                    .disabled(!self.is_editable())
                    .on_click(cx.listener(|form, _, _, cx| {
                        form.choose_value("items", Some(NewType::Kind(Kind::String).schema()), cx);
                    })),
            ),
        };
        Field::new("Items", content.min_h(px(32.))).into_any_element()
    }

    fn allowed_values(&self, schema: &Schema, cx: &Context<Self>) -> AnyElement {
        let values = schema.get("enum").and_then(Value::as_array);
        let count = values.map_or(0, Vec::len);
        let chips = values.into_iter().flatten().take(MOST_VALUES).enumerate();
        let chips = chips.map(|(index, value)| {
            let chip = Chip::new(clip(&text_of(value)));
            if !self.is_editable() {
                return chip;
            }
            let value = value.clone();
            chip.on_remove(
                ("remove-value", index),
                cx.listener(move |form, _, _, cx| form.remove_value(value.clone(), cx)),
            )
        });
        let hidden = count.saturating_sub(MOST_VALUES);
        let more = (hidden > 0).then(|| note(format!("and {hidden} more in the source")).color(cx.colors().muted));
        let none = (count == 0).then(|| code("Any value").color(cx.colors().muted));
        let list = line()
            .flex_wrap()
            .children(none)
            .children(chips)
            .children(more)
            .child(self.new_value(cx));
        let problem = self.new_value.as_ref().and_then(|value| value.problem.clone());
        Field::new("Allowed values", list).error(problem).into_any_element()
    }

    fn new_value(&self, cx: &Context<Self>) -> AnyElement {
        match &self.new_value {
            Some(value) => div()
                .w(px(180.))
                .child(
                    TextField::new(&value.input)
                        .accessible_label("New allowed value")
                        .invalid(value.problem.is_some()),
                )
                .into_any_element(),
            None => IconButton::new("add-value", Icon::Plus, "Add an allowed value")
                .disabled(!self.is_editable())
                .on_click(cx.listener(|form, _, window, cx| form.start_value(window, cx)))
                .into_any_element(),
        }
    }

    fn field_grid(&self, elsewhere: &[&str], window: &Window, cx: &Context<Self>) -> AnyElement {
        let mut rows = column().gap(px(14.));
        let mut waiting: Option<AnyElement> = None;
        for field in &self.fields {
            let FieldTarget::Keyword(name) = field.info.target else {
                waiting = Some(field.element(self.is_editable(), window, cx));
                continue;
            };
            if elsewhere.contains(&name) {
                continue;
            }
            let element = field.element(self.is_editable(), window, cx);
            let element = if name == FORMAT {
                self.with_formats(element, cx)
            } else {
                element
            };
            if name == DESCRIPTION {
                rows = rows
                    .children(waiting.take().map(|alone| pair(alone, div())))
                    .child(element);
            } else if let Some(first) = waiting.take() {
                rows = rows.child(pair(first, element));
            } else {
                waiting = Some(element);
            }
        }
        rows.children(waiting.map(|alone| pair(alone, div())))
            .into_any_element()
    }

    fn with_formats(&self, field: AnyElement, cx: &Context<Self>) -> AnyElement {
        let is_text = self.schema().as_object().and_then(kind_of) == Some(Kind::String);
        if !is_text || !self.is_editable() {
            return field;
        }
        let form = cx.weak_entity();
        let items = STRING_FORMATS.map(|format| {
            let form = form.clone();
            MenuItem::new(format).on_select(move |_, window, cx| {
                let _ = form.update(cx, |form, cx| form.choose_format(format, window, cx));
            })
        });
        let menu = MenuButton::icon("formats", Icon::Down, "Common formats").menu(Menu::new().items(items));
        line()
            .items_end()
            .gap(px(4.))
            .child(div().flex_1().min_w_0().child(field))
            .child(div().flex_none().pb(px(2.)).child(menu))
            .into_any_element()
    }

    fn flags(&self, schema: &Schema, cx: &Context<Self>) -> AnyElement {
        let version = self.version();
        let is_locked = !self.is_editable();
        let can_be_null = !value_types(schema).is_empty();
        let null = can_be_null.then(|| {
            Checkbox::new("nullable", is_nullable(schema, version))
                .label("Can be null")
                .disabled(is_locked)
                .on_change(cx.listener(|form, on: &bool, _, cx| form.switch_null(*on, cx)))
        });
        let flags = flags_for(schema, version, property_name(&self.subject).is_some());
        let flags = flags.into_iter().map(|flag| {
            Checkbox::new(flag.keyword, has_flag(schema, flag.keyword))
                .label(flag.title)
                .disabled(is_locked)
                .on_change(cx.listener(move |form, on: &bool, _, cx| form.switch(flag.keyword, *on, cx)))
        });
        line()
            .flex_wrap()
            .gap_x(px(20.))
            .gap_y(px(10.))
            .children(null)
            .children(flags)
            .into_any_element()
    }

    fn combination(&self, title: &str, members: &[Value], cx: &Context<Self>) -> AnyElement {
        let intro = format!("A value has to match {title} these. Add or remove them in the source view.");
        let notice = Notice::new(Icon::Braces, intro).trailing(self.source_button("combination-source", cx));
        let parts = members.iter().take(MOST_PARTS).enumerate().map(|(index, member)| {
            let label = type_label(member);
            let linked = match Shape::of(member) {
                Shape::Link(reference) => linked_schema(reference),
                _ => None,
            };
            match linked.filter(|name| self.snapshot.outline.schema(name).is_some()) {
                Some(name) => Chip::new(label).icon(Icon::Link).on_click(
                    (gpui_kit::SharedString::from(title.to_owned()), index),
                    cx.listener(move |_, _, _, cx| cx.emit(FormEvent::OpenSchema(name.clone()))),
                ),
                None => Chip::new(label),
            }
        });
        let hidden = members.len().saturating_sub(MOST_PARTS);
        let more = (hidden > 0).then(|| note(format!("and {hidden} more")).color(cx.colors().muted));
        column()
            .gap(px(10.))
            .child(notice)
            .child(line().flex_wrap().children(parts).children(more))
            .into_any_element()
    }

    fn unhandled(&self, schema: &Schema, cx: &Context<Self>) -> AnyElement {
        let version = self.version();
        let is_property = property_name(&self.subject).is_some();
        let fields = fields_for(self.schema(), version, false);
        let flags = flags_for(schema, version, is_property);
        let names = unhandled_keywords(schema, &fields, &flags, version);
        if names.is_empty() {
            return div().into_any_element();
        }
        let hidden = names.len().saturating_sub(MOST_KEYWORDS);
        let shown: Vec<_> = names.iter().take(MOST_KEYWORDS).map(|name| clip(name)).collect();
        let more = if hidden > 0 {
            format!(" and {hidden} more")
        } else {
            String::new()
        };
        let text = format!("Also in the source: {}{more}", shown.join(", "));
        line()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(note(text).wrap().color(cx.colors().muted)),
            )
            .child(self.source_button("unhandled-source", cx))
            .into_any_element()
    }
}

fn unusual_type(schema: &Schema) -> String {
    let types = value_types(schema);
    if types.is_empty() {
        "any type".to_owned()
    } else {
        types.join(" or ")
    }
}

fn pair(first: impl IntoElement, second: impl IntoElement) -> AnyElement {
    let half = |content: AnyElement| -> Div { div().flex_1().min_w_0().child(content) };
    div()
        .flex()
        .w_full()
        .min_w_0()
        .gap(px(16.))
        .child(half(first.into_any_element()))
        .child(half(second.into_any_element()))
        .map(|row| row.items_start())
        .into_any_element()
}
