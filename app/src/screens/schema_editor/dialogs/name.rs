use gpui_kit::{
    Context, Entity, EventEmitter, IntoElement, ParentElement, Render, SharedString, Styled, Subscription, Window,
    component::input::{InputEvent, InputState},
    prelude::FluentBuilder,
    px,
};
use kitten_spec::Pointer;
use kitten_ui::prelude::*;
use kitten_ui::text_field::text_state;

use crate::screens::schema_editor::edit::{NewProperty, NewType, add_property, add_schema, rename_schema};
use crate::screens::schema_editor::model::clip;
use crate::screens::schema_editor::model::kind::Kind;
use crate::screens::schema_editor::run::{Outcome, run};
use crate::state::OpenDocument;

#[derive(Clone, Debug, PartialEq)]
pub enum Purpose {
    AddSchema,
    RenameSchema(String),
    AddProperty { object: Pointer, owner: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum NameEvent {
    Closed,
    SchemaAdded(String),
    SchemaRenamed { from: String, to: String },
    PropertyAdded(Pointer),
}

pub struct NameDialog {
    document: Entity<OpenDocument>,
    purpose: Purpose,
    name: Entity<InputState>,
    kind: Kind,
    is_required: bool,
    problem: Option<SharedString>,
    is_busy: bool,
    _name_events: Subscription,
}

impl EventEmitter<NameEvent> for NameDialog {}

impl NameDialog {
    pub fn new(document: Entity<OpenDocument>, purpose: Purpose, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (name, kind) = match &purpose {
            Purpose::AddSchema => ("", Kind::Object),
            Purpose::RenameSchema(name) => (name.as_str(), Kind::Object),
            Purpose::AddProperty { .. } => ("", Kind::String),
        };
        let name = text_state(name.to_owned(), "", window, cx);
        let name_events = cx.subscribe_in(&name, window, |dialog, _, event: &InputEvent, _, cx| match event {
            InputEvent::PressEnter { .. } => dialog.confirm(cx),
            InputEvent::Change => {
                dialog.problem = None;
                cx.notify();
            }
            _ => {}
        });
        cx.on_next_frame(window, |dialog, window, cx| dialog.focus_name(window, cx));
        Self {
            document,
            purpose,
            name,
            kind,
            is_required: false,
            problem: None,
            is_busy: false,
            _name_events: name_events,
        }
    }

    pub(in crate::screens::schema_editor) fn focus_name(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.name.update(cx, |name, cx| {
            name.focus(window, cx);
            name.select_all(window, cx);
        });
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        if self.is_busy {
            return;
        }
        let name = self.name.read(cx).value().to_string();
        let new_type = NewType::Kind(self.kind);
        match self.purpose.clone() {
            Purpose::AddSchema => {
                let added = run(&self.document, move |spec| add_schema(spec, &name, &new_type), cx);
                self.finish(added, NameEvent::SchemaAdded, cx);
            }
            Purpose::RenameSchema(from) => {
                let old = from.clone();
                let renamed = run(&self.document, move |spec| rename_schema(spec, &old, &name), cx);
                self.finish(renamed, |to| NameEvent::SchemaRenamed { from, to }, cx);
            }
            Purpose::AddProperty { object, .. } => {
                let new = NewProperty {
                    object,
                    name,
                    new_type,
                    is_required: self.is_required,
                };
                let added = run(&self.document, move |spec| add_property(spec, &new), cx);
                self.finish(added, NameEvent::PropertyAdded, cx);
            }
        }
    }

    fn finish<T: 'static>(
        &mut self,
        outcome: Outcome<T>,
        event: impl FnOnce(T) -> NameEvent + 'static,
        cx: &mut Context<Self>,
    ) {
        self.is_busy = true;
        cx.notify();
        cx.spawn(async move |dialog, cx| {
            let outcome = outcome.await;
            let _ = dialog.update(cx, |dialog, cx| {
                dialog.is_busy = false;
                match outcome {
                    Ok(value) => cx.emit(event(value)),
                    Err(message) => dialog.problem = Some(message),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn title(&self) -> String {
        match &self.purpose {
            Purpose::AddSchema => "Add schema".to_owned(),
            Purpose::RenameSchema(name) => format!("Rename {}", clip(name)),
            Purpose::AddProperty { owner, .. } => format!("Add property to {}", clip(owner)),
        }
    }

    fn type_field(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let selected = Kind::ALL.iter().position(|kind| *kind == self.kind);
        let select = Select::new("new-type", "Type", selected)
            .options(Kind::ALL.map(Kind::name))
            .on_select(cx.listener(|dialog, index: &usize, _, cx| {
                if let Some(kind) = Kind::ALL.get(*index) {
                    dialog.kind = *kind;
                    cx.notify();
                }
            }));
        Field::new("Type", line().child(select))
    }
}

impl Render for NameDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_rename = matches!(self.purpose, Purpose::RenameSchema(_));
        let is_property = matches!(self.purpose, Purpose::AddProperty { .. });
        let action = if is_rename { "Rename" } else { "Add" };
        let name = TextField::new(&self.name)
            .accessible_label("Name")
            .invalid(self.problem.is_some());
        let name = Field::new("Name", name)
            .when(is_rename, |field| {
                field.hint("Every link to this schema is updated too.")
            })
            .error(self.problem.clone());
        let body = column()
            .gap(px(14.))
            .p(px(14.))
            .child(name)
            .when(!is_rename, |body| body.child(self.type_field(cx)))
            .when(is_property, |body| {
                body.child(
                    Checkbox::new("new-required", self.is_required)
                        .label("Required")
                        .on_change(cx.listener(|dialog, on: &bool, _, cx| {
                            dialog.is_required = *on;
                            cx.notify();
                        })),
                )
            });
        Dialog::new("schema-name-dialog", self.title())
            .width(440.)
            .on_close(cx.listener(|_, (), _, cx| cx.emit(NameEvent::Closed)))
            .child(body)
            .footer(spacer())
            .footer(Button::new("cancel", "Cancel").on_click(cx.listener(|_, _, _, cx| cx.emit(NameEvent::Closed))))
            .footer(
                Button::new("confirm", action)
                    .primary()
                    .disabled(self.is_busy)
                    .on_click(cx.listener(|dialog, _, _, cx| dialog.confirm(cx))),
            )
    }
}
