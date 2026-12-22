use gpui_kit::{
    Context, DismissEvent, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled, Subscription, Window,
    component::input::InputEvent, component::input::InputState, div, prelude::FluentBuilder, px,
};
use kitten_ui::{prelude::*, text_field::text_state};

use super::server_form::{ServerForm, VariableForm, template_names};
use crate::state::OpenDocument;

const MAX_EDITED_VARIABLES: usize = 30;

struct VariableInputs {
    original: Option<String>,
    name: Entity<InputState>,
    default: Entity<InputState>,
    allowed: Entity<InputState>,
}

pub struct ServerDialog {
    document: Entity<OpenDocument>,
    index: Option<usize>,
    before: ServerForm,
    pub(super) url: Entity<InputState>,
    description: Entity<InputState>,
    variables: Vec<VariableInputs>,
    hidden_variables: usize,
    error: Option<String>,
    subscriptions: Vec<Subscription>,
}

impl EventEmitter<DismissEvent> for ServerDialog {}

impl ServerDialog {
    pub fn new(
        document: Entity<OpenDocument>,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let server = index.and_then(|index| document.read(cx).outline().servers.get(index).cloned());
        let mut before = server.as_ref().map(ServerForm::of).unwrap_or_default();
        let hidden_variables = before.variables.len().saturating_sub(MAX_EDITED_VARIABLES);
        before.variables.truncate(MAX_EDITED_VARIABLES);
        let url = text_state(before.url.clone(), "https://api.example.com", window, cx);
        let description = text_state(before.description.clone(), "Production", window, cx);
        let mut dialog = Self {
            document,
            index,
            url,
            description,
            variables: Vec::new(),
            hidden_variables,
            error: None,
            subscriptions: Vec::new(),
            before,
        };
        dialog.submit_on_enter(dialog.url.clone(), window, cx);
        dialog.submit_on_enter(dialog.description.clone(), window, cx);
        for variable in dialog.before.variables.clone() {
            dialog.add_inputs(variable, window, cx);
        }
        dialog
    }

    fn submit_on_enter(&mut self, input: Entity<InputState>, window: &mut Window, cx: &mut Context<Self>) {
        let subscription = cx.subscribe_in(&input, window, |dialog, _, event, _, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                dialog.save(cx);
            }
        });
        self.subscriptions.push(subscription);
    }

    fn add_inputs(&mut self, variable: VariableForm, window: &mut Window, cx: &mut Context<Self>) {
        let inputs = VariableInputs {
            original: variable.original,
            name: text_state(variable.name, "region", window, cx),
            default: text_state(variable.default, "eu", window, cx),
            allowed: text_state(variable.allowed, "eu, us", window, cx),
        };
        self.submit_on_enter(inputs.name.clone(), window, cx);
        self.submit_on_enter(inputs.default.clone(), window, cx);
        self.submit_on_enter(inputs.allowed.clone(), window, cx);
        self.variables.push(inputs);
    }

    fn add_variable(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = self.form(cx);
        let undeclared =
            template_names(&form.url).find(|name| !form.variables.iter().any(|variable| variable.name == *name));
        let variable = VariableForm {
            name: undeclared.unwrap_or_default().to_owned(),
            ..VariableForm::default()
        };
        self.add_inputs(variable, window, cx);
        cx.notify();
    }

    fn remove_variable(&mut self, at: usize, cx: &mut Context<Self>) {
        if at < self.variables.len() {
            self.variables.remove(at);
            cx.notify();
        }
    }

    pub fn form(&self, cx: &Context<Self>) -> ServerForm {
        let text = |input: &Entity<InputState>| input.read(cx).value().trim().to_owned();
        let variables = self.variables.iter().map(|inputs| VariableForm {
            original: inputs.original.clone(),
            name: text(&inputs.name),
            default: text(&inputs.default),
            allowed: inputs.allowed.read(cx).value().to_string(),
        });
        ServerForm {
            url: text(&self.url),
            description: text(&self.description),
            variables: variables.collect(),
        }
    }

    pub fn save(&mut self, cx: &mut Context<Self>) {
        let form = self.form(cx);
        let before = self.index.map(|_| &self.before);
        if let Err(message) = form.check(before) {
            self.show_error(message, cx);
            return;
        }
        let (index, before) = (self.index, self.before.clone());
        let saved = form.clone();
        let edited = self.document.update(cx, |document, cx| {
            document.try_edit(
                move |spec| match index {
                    Some(index) => saved.save(spec, index, &before),
                    None => saved.add(spec),
                },
                cx,
            )
        });
        cx.spawn(async move |dialog, cx| {
            let outcome = edited.await;
            let _ = dialog.update(cx, |dialog, cx| match outcome {
                Ok(()) => dialog.finish(&form.url, cx),
                Err(error) => dialog.show_error(error.to_string(), cx),
            });
        })
        .detach();
    }

    fn finish(&mut self, url: &str, cx: &mut Context<Self>) {
        let selection = self.document.read(cx).server_selection();
        let was_chosen =
            self.index.is_some() && !selection.uses_custom && selection.url.as_ref() == Some(&self.before.url);
        if was_chosen && url != self.before.url {
            self.document.update(cx, |document, cx| document.choose_server(url, cx));
        }
        cx.emit(DismissEvent);
    }

    fn show_error(&mut self, message: String, cx: &mut Context<Self>) {
        self.error = Some(message);
        cx.notify();
    }

    fn variable_row(&self, at: usize, inputs: &VariableInputs, cx: &mut Context<Self>) -> impl IntoElement {
        let field = |title: &'static str, input: &Entity<InputState>| {
            let label = format!("{title} of variable {}", at + 1);
            div()
                .flex_1()
                .min_w_0()
                .child(Field::new(title, TextField::new(input).accessible_label(label)))
        };
        div()
            .flex()
            .items_end()
            .gap(px(8.))
            .child(field("Name", &inputs.name))
            .child(field("Default", &inputs.default))
            .child(field("Allowed values", &inputs.allowed))
            .child(
                div().pb(px(2.)).child(
                    IconButton::new(("remove-variable", at), Icon::Trash, "Remove variable")
                        .on_click(cx.listener(move |dialog, _, _, cx| dialog.remove_variable(at, cx))),
                ),
            )
    }
}

impl Render for ServerDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title = if self.index.is_some() {
            "Edit server"
        } else {
            "Add server"
        };
        let rows: Vec<_> = self
            .variables
            .iter()
            .enumerate()
            .map(|(at, inputs)| self.variable_row(at, inputs, cx).into_any_element())
            .collect();
        let hidden = self.hidden_variables;
        Dialog::new("server-dialog", title)
            .width(620.)
            .on_close(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .p(px(16.))
                    .child(Field::new("URL", TextField::new(&self.url).accessible_label("URL")))
                    .child(
                        Field::new(
                            "Description",
                            TextField::new(&self.description).accessible_label("Description"),
                        )
                        .hint("Used as the server's name."),
                    )
                    .child(subheading("Variables"))
                    .child(
                        note("Write {name} in the URL to use one. Separate allowed values with commas.")
                            .wrap()
                            .color(cx.colors().muted),
                    )
                    .children(rows)
                    .when(hidden > 0, |body| {
                        body.child(note(format!("{hidden} more variables can be edited in the source view.")).wrap())
                    })
                    .child(
                        div().flex().child(
                            Button::new("add-variable", "Add variable")
                                .icon(Icon::Plus)
                                .on_click(cx.listener(|dialog, _, window, cx| dialog.add_variable(window, cx))),
                        ),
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
                Button::new("save-server", "Save")
                    .primary()
                    .on_click(cx.listener(|dialog, _, _, cx| dialog.save(cx))),
            )
    }
}
