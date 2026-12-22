use gpui_kit::{
    Context, DismissEvent, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled, Subscription, Window,
    component::input::InputEvent, component::input::InputState, div, prelude::FluentBuilder, px,
};
use kitten_ui::{prelude::*, text_field::text_state};

use super::scheme_form::{LOCATIONS, SchemeForm, SchemeType};
use crate::state::OpenDocument;

pub struct SchemeDialog {
    document: Entity<OpenDocument>,
    before: Option<SchemeForm>,
    form: SchemeForm,
    pub(super) name: Entity<InputState>,
    parameter: Entity<InputState>,
    format: Entity<InputState>,
    description: Entity<InputState>,
    error: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<DismissEvent> for SchemeDialog {}

impl SchemeDialog {
    pub fn new(
        document: Entity<OpenDocument>,
        before: Option<SchemeForm>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let form = before.clone().unwrap_or_default();
        let name = text_state(form.name.clone(), "apiKey", window, cx);
        let parameter = text_state(form.parameter.clone(), "X-API-Key", window, cx);
        let format = text_state(form.format.clone(), "JWT", window, cx);
        let description = text_state(form.description.clone(), "What it gives access to", window, cx);
        let subscriptions = [&name, &parameter, &format, &description]
            .map(|input| {
                cx.subscribe_in(input, window, |dialog: &mut Self, _, event, _, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        dialog.save(cx);
                    }
                })
            })
            .into();
        Self {
            document,
            before,
            form,
            name,
            parameter,
            format,
            description,
            error: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn filled_form(&self, cx: &Context<Self>) -> SchemeForm {
        let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_owned();
        SchemeForm {
            name: text(&self.name),
            parameter: text(&self.parameter),
            format: text(&self.format),
            description: text(&self.description),
            ..self.form.clone()
        }
    }

    pub fn save(&mut self, cx: &mut Context<Self>) {
        let form = self.filled_form(cx);
        if let Err(message) = form.check() {
            self.show_error(message, cx);
            return;
        }
        let before = self.before.clone();
        let saved = form.clone();
        let edited = self.document.update(cx, |document, cx| {
            document.try_edit(
                move |spec| match &before {
                    Some(before) => saved.save(spec, before),
                    None => saved.add(spec),
                },
                cx,
            )
        });
        cx.spawn(async move |dialog, cx| {
            let outcome = edited.await;
            let _ = dialog.update(cx, |dialog, cx| match outcome {
                Ok(()) => dialog.finish(&form.name, cx),
                Err(error) => dialog.show_error(error.to_string(), cx),
            });
        })
        .detach();
    }

    fn finish(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(before) = self.before.as_ref().filter(|before| before.name != name) {
            move_secrets(&self.document, &before.name, name, cx);
        }
        cx.emit(DismissEvent);
    }

    fn show_error(&mut self, message: String, cx: &mut Context<Self>) {
        self.error = Some(message);
        cx.notify();
    }

    fn type_choice(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = SchemeType::ALL.iter().position(|kind| *kind == self.form.kind);
        SchemeType::ALL
            .iter()
            .fold(
                SegmentedControl::new("scheme-type", "Type", selected),
                |control, kind| control.choice(kind.title()),
            )
            .on_select(cx.listener(|dialog, index: &usize, _, cx| {
                if let Some(kind) = SchemeType::ALL.get(*index) {
                    dialog.form.kind = *kind;
                    cx.notify();
                }
            }))
    }

    fn location_choice(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = LOCATIONS.iter().position(|location| *location == self.form.location);
        LOCATIONS
            .iter()
            .fold(
                SegmentedControl::new("scheme-location", "Sent in", selected),
                |control, location| control.choice(location.key()),
            )
            .on_select(cx.listener(|dialog, index: &usize, _, cx| {
                if let Some(location) = LOCATIONS.get(*index) {
                    dialog.form.location = *location;
                    cx.notify();
                }
            }))
    }
}

fn move_secrets(document: &Entity<OpenDocument>, from: &str, to: &str, cx: &mut Context<SchemeDialog>) {
    let (vault, slots) = {
        let document = document.read(cx);
        (document.vault().clone(), document.credential_slots())
    };
    let moves: Vec<_> = {
        let vault = vault.read(cx);
        slots
            .into_iter()
            .filter(|slot| slot.scheme == to)
            .filter_map(|slot| {
                let mut old = slot.clone();
                old.scheme = from.to_owned();
                let secret = vault.get(&old)?.clone();
                Some((old, slot, secret))
            })
            .collect()
    };
    vault.update(cx, |vault, cx| {
        let mut old_slots = Vec::new();
        for (old, new, secret) in moves {
            vault.set(new, secret, cx);
            old_slots.push(old);
        }
        if !old_slots.is_empty() {
            vault.clear(old_slots, cx);
        }
    });
}

impl Render for SchemeDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = if self.before.is_some() {
            "Edit scheme"
        } else {
            "Add scheme"
        };
        let renaming = self.before.is_some();
        let field = |title: &'static str, input: &Entity<InputState>| {
            Field::new(title, TextField::new(input).accessible_label(title))
        };
        let name = field("Name", &self.name);
        let name = if renaming {
            name.hint("Endpoints that use it, and your saved values, move to the new name.")
        } else {
            name.hint("Endpoints refer to the scheme by this name.")
        };
        let kind = self.form.kind;
        let type_choice = Field::new("Type", self.type_choice(cx));
        let location = (kind == SchemeType::ApiKey).then(|| Field::new("Sent in", self.location_choice(cx)));
        Dialog::new("scheme-dialog", title)
            .width(520.)
            .on_close(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .p(px(16.))
                    .child(name)
                    .child(type_choice)
                    .children(location)
                    .when(kind == SchemeType::ApiKey, |body| {
                        body.child(field("Parameter name", &self.parameter))
                    })
                    .when(kind == SchemeType::Bearer, |body| {
                        body.child(field("Token format", &self.format).hint("Optional, such as JWT."))
                    })
                    .child(field("Description", &self.description))
                    .child(
                        note("The key, token or password itself is typed in the Auth panel and never goes into the spec.")
                            .wrap()
                            .color(cx.colors().muted),
                    )
                    .children(
                        self.error
                            .clone()
                            .map(|error| note(error).wrap().color(cx.colors().server)),
                    ),
            )
            .footer(spacer())
            .footer(Button::new("cancel", "Cancel").on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))))
            .footer(
                Button::new("save-scheme", "Save")
                    .primary()
                    .on_click(cx.listener(|dialog, _, _, cx| dialog.save(cx))),
            )
    }
}
