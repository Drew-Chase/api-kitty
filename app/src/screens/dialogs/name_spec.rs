use gpui_kit::{
    Context, DismissEvent, Entity, EventEmitter, Focusable, IntoElement, ParentElement, Render, Styled, Subscription,
    Window,
    component::input::{InputEvent, InputState},
    px,
};
use kitten_spec::NAME_KEY;
use kitten_ui::{prelude::*, text_field::text_state};

use crate::state::OpenDocument;

pub struct NameSpecDialog {
    document: Entity<OpenDocument>,
    name: Entity<InputState>,
    _typing: Subscription,
}

impl EventEmitter<DismissEvent> for NameSpecDialog {}

impl NameSpecDialog {
    pub fn new(document: Entity<OpenDocument>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let current = document.read(cx).outline().name.clone().unwrap_or_default();
        let file_name = document.read(cx).file_name();
        let name = text_state(&current, &file_name, window, cx);
        let focus = name.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        let typing = cx.subscribe(&name, |dialog, _, event, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                dialog.apply(cx);
            }
        });
        Self {
            document,
            name,
            _typing: typing,
        }
    }

    fn apply(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().to_string();
        cx.emit(DismissEvent);
        self.document
            .update(cx, |document, cx| document.edit(move |spec| spec.set_name(&name), cx));
    }
}

impl Render for NameSpecDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let name = TextField::new(&self.name).accessible_label("Display name");
        let hint = format!("Kept in the spec as {NAME_KEY}. Leave it empty to show the file name.");
        let content = column().p(px(16.)).child(Field::new("Display name", name).hint(hint));
        let cancel = Button::new("cancel", "Cancel").on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)));
        let apply = Button::new("apply", "Set name")
            .primary()
            .on_click(cx.listener(|dialog, _, _, cx| dialog.apply(cx)));
        Dialog::new("name-spec", "Set display name")
            .width(480.)
            .on_close(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .child(content)
            .footer(spacer())
            .footer(cancel)
            .footer(apply)
    }
}
