use gpui_kit::{
    Context, DismissEvent, Entity, EventEmitter, Focusable, IntoElement, ParentElement, Render, Styled, Subscription,
    Task, Window,
    component::input::{InputEvent, InputState},
    div, px,
};
use kitten_spec::{Method, SpecError};
use kitten_ui::{method::method_color, prelude::*, text_field::text_state};

use crate::state::{AppState, EditError, OpenDocument, OperationKey, View};

const METHOD_WIDTH: f32 = 116.;

pub struct NewEndpointDialog {
    state: AppState,
    document: Option<Entity<OpenDocument>>,
    method: Method,
    path: Entity<InputState>,
    error: Option<String>,
    adding: Option<Task<()>>,
    _typing: Subscription,
}

impl EventEmitter<DismissEvent> for NewEndpointDialog {}

impl NewEndpointDialog {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let path = text_state("/", "/cats/{catId}", window, cx);
        let focus = path.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        let typing = cx.subscribe(&path, |dialog, _, event, cx| match event {
            InputEvent::Change => {
                dialog.error = None;
                cx.notify();
            }
            InputEvent::PressEnter { .. } => dialog.add(cx),
            _ => {}
        });
        Self {
            document: state.active_document(cx),
            state,
            method: Method::Get,
            path,
            error: None,
            adding: None,
            _typing: typing,
        }
    }

    fn add(&mut self, cx: &mut Context<Self>) {
        let (Some(document), None) = (self.document.clone(), &self.adding) else {
            return;
        };
        let key = OperationKey::new(self.method, self.path.read(cx).value().trim());
        let wanted = key.clone();
        let added = document.update(cx, |document, cx| {
            document.try_edit(move |spec| spec.add_operation(&wanted.path, wanted.method), cx)
        });
        self.adding = Some(cx.spawn(async move |dialog, cx| {
            let added = added.await;
            let _ = dialog.update(cx, |dialog, cx| {
                match added {
                    Ok(_) => dialog.show(&document, key, cx),
                    Err(error) => dialog.error = Some(explain(&error, &key)),
                }
                if let Some(finished) = dialog.adding.take() {
                    finished.detach();
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn show(&self, document: &Entity<OpenDocument>, key: OperationKey, cx: &mut Context<Self>) {
        document.update(cx, |document, cx| document.open_operation(key, cx));
        self.state
            .workspace
            .update(cx, |workspace, cx| workspace.show_view(View::Endpoints, cx));
        cx.emit(DismissEvent);
    }

    fn method_choice(&self, cx: &Context<Self>) -> Select {
        let colors = cx.colors();
        let selected = Method::ALL.iter().position(|method| *method == self.method);
        let options = Method::ALL.map(|method| {
            let name = method.to_string();
            let color = method_color(&name, colors);
            SelectOption::new(name).color(color)
        });
        Select::new("method", "Method", selected)
            .width(px(METHOD_WIDTH))
            .options(options)
            .on_select(cx.listener(|dialog, index: &usize, _, cx| {
                if let Some(method) = Method::ALL.get(*index) {
                    dialog.method = *method;
                    dialog.error = None;
                    cx.notify();
                }
            }))
    }
}

fn explain(error: &EditError, key: &OperationKey) -> String {
    match error {
        EditError::Spec(SpecError::AlreadyExists(_)) => format!("{key} is already in this spec."),
        error => error.to_string(),
    }
}

impl Render for NewEndpointDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let path = TextField::new(&self.path)
            .accessible_label("Path")
            .invalid(self.error.is_some());
        let path = Field::new("Path", path)
            .hint("Put parameters in braces, such as /cats/{catId}.")
            .error(self.error.clone());
        let content = div()
            .flex()
            .items_start()
            .gap(px(12.))
            .p(px(16.))
            .child(Field::new("Method", self.method_choice(cx)))
            .child(div().flex_1().min_w_0().child(path));
        let cancel = Button::new("cancel", "Cancel").on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)));
        let add = Button::new("add", "Add endpoint")
            .primary()
            .icon(Icon::Plus)
            .disabled(self.adding.is_some())
            .on_click(cx.listener(|dialog, _, _, cx| dialog.add(cx)));
        Dialog::new("new-endpoint", "New endpoint")
            .on_close(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .child(content)
            .footer(spacer())
            .footer(cancel)
            .footer(add)
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/dialogs/new_endpoint.rs"]
mod tests;
