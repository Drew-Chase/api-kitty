use gpui_kit::{
    Context, DismissEvent, Entity, EventEmitter, Focusable, IntoElement, ParentElement, Render, Styled, Subscription,
    Window,
    component::input::{InputEvent, InputState},
    px,
};
use kitten_spec::Format;
use kitten_ui::{prelude::*, text_field::text_state};

use crate::state::AppState;

const FORMATS: [(Format, &str); 2] = [(Format::Yaml, "YAML"), (Format::Json, "JSON")];

pub struct NewSpecDialog {
    state: AppState,
    title: Entity<InputState>,
    format: usize,
    needs_title: bool,
    _typing: Subscription,
}

impl EventEmitter<DismissEvent> for NewSpecDialog {}

impl NewSpecDialog {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title = text_state("", "Whisker Cafe", window, cx);
        let focus = title.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        let typing = cx.subscribe(&title, |dialog, _, event, cx| match event {
            InputEvent::Change => {
                dialog.needs_title = false;
                cx.notify();
            }
            InputEvent::PressEnter { .. } => dialog.create(cx),
            _ => {}
        });
        Self {
            state,
            title,
            format: 0,
            needs_title: false,
            _typing: typing,
        }
    }

    fn create(&mut self, cx: &mut Context<Self>) {
        let title = self.title.read(cx).value().trim().to_owned();
        if title.is_empty() {
            self.needs_title = true;
            cx.notify();
            return;
        }
        let (format, _) = FORMATS[self.format];
        cx.emit(DismissEvent);
        self.state
            .workspace
            .update(cx, |workspace, cx| workspace.create(&title, format, cx));
    }
}

impl Render for NewSpecDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let error = self.needs_title.then_some("Give the API a title.");
        let title = TextField::new(&self.title)
            .accessible_label("Title")
            .invalid(self.needs_title);
        let formats = SegmentedControl::new("format", "File format", Some(self.format));
        let formats = FORMATS.iter().fold(formats, |control, (_, name)| control.choice(*name));
        let formats = formats.on_select(cx.listener(|dialog, index: &usize, _, cx| {
            dialog.format = (*index).min(FORMATS.len() - 1);
            cx.notify();
        }));
        let content = column()
            .gap(px(12.))
            .p(px(16.))
            .child(Field::new("Title", title).error(error))
            .child(Field::new("File format", line().child(formats)).hint("You choose where to save it later."));
        let cancel = Button::new("cancel", "Cancel").on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)));
        let create = Button::new("create", "Create spec")
            .primary()
            .icon(Icon::Plus)
            .on_click(cx.listener(|dialog, _, _, cx| dialog.create(cx)));
        Dialog::new("new-spec", "New spec")
            .width(480.)
            .on_close(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .child(content)
            .footer(spacer())
            .footer(cancel)
            .footer(create)
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/dialogs/new_spec.rs"]
mod tests;
