use gpui_kit::{
    Context, Entity, EntityId, Focusable, IntoElement, ParentElement, SharedString, Styled, Subscription, Window,
    component::input::{InputEvent, InputState},
    div, px,
};
use kitten_ui::prelude::*;
use kitten_ui::text_field::text_state;

use super::ResponsePanel;
use crate::response::{ExampleError, SavedExample};
use crate::state::OperationKey;

pub(super) struct SaveExample {
    key: OperationKey,
    name: Entity<InputState>,
    status: u16,
    error: Option<SharedString>,
    is_saving: bool,
    _events: Subscription,
}

impl ResponsePanel {
    #[cfg(test)]
    pub(super) fn dialog_error(&self) -> Option<SharedString> {
        self.save_example.as_ref()?.error.clone()
    }

    #[cfg(test)]
    pub(super) fn dialog_name(&self) -> Option<Entity<InputState>> {
        self.save_example.as_ref().map(|dialog| dialog.name.clone())
    }

    pub(super) fn open_save_example(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(key), Some(summary)) = (self.key(cx), &self.answer) else {
            return;
        };
        let status = summary.status();
        let name = text_state("", "Weekend visit", window, cx);
        let events = cx.subscribe_in(&name, window, |panel, _, event: &InputEvent, _, cx| match event {
            InputEvent::PressEnter { .. } => panel.save_example(cx),
            InputEvent::Change => panel.clear_example_error(cx),
            _ => {}
        });
        let field = name.clone();
        cx.on_next_frame(window, move |_, window, cx| {
            field.focus_handle(cx).focus(window, cx);
        });
        self.save_example = Some(SaveExample {
            key,
            name,
            status,
            error: None,
            is_saving: false,
            _events: events,
        });
        cx.notify();
    }

    fn close_save_example(&mut self, cx: &mut Context<Self>) {
        self.save_example = None;
        cx.notify();
    }

    fn clear_example_error(&mut self, cx: &mut Context<Self>) {
        if let Some(dialog) = &mut self.save_example {
            dialog.error = None;
            cx.notify();
        }
    }

    pub(super) fn save_example(&mut self, cx: &mut Context<Self>) {
        let (Some(document), Some(dialog)) = (self.document.clone(), &mut self.save_example) else {
            return;
        };
        if dialog.is_saving {
            return;
        }
        dialog.is_saving = true;
        let key = dialog.key.clone();
        let name = dialog.name.read(cx).value().trim().to_owned();
        let field = dialog.name.entity_id();
        let saving = document.update(cx, |document, cx| {
            document.save_response_as_example(&key, name.clone(), cx)
        });
        cx.spawn(async move |panel, cx| {
            let saved = saving.await;
            let _ = panel.update(cx, |panel, cx| panel.finish_saving(field, &name, saved, cx));
        })
        .detach();
    }

    fn finish_saving(
        &mut self,
        field: EntityId,
        name: &str,
        saved: Result<SavedExample, ExampleError>,
        cx: &mut Context<Self>,
    ) {
        match saved {
            Ok(saved) => {
                self.save_example = self
                    .save_example
                    .take()
                    .filter(|dialog| dialog.name.entity_id() != field);
                let message = saved_message(name, saved.hid_secrets);
                let workspace = self.state.workspace.clone();
                workspace.update(cx, |workspace, cx| workspace.notify_info(message, cx));
            }
            Err(error) => {
                let saved_dialog = self.save_example.as_mut();
                if let Some(dialog) = saved_dialog.filter(|dialog| dialog.name.entity_id() == field) {
                    dialog.is_saving = false;
                    dialog.error = Some(error.to_string().into());
                }
            }
        }
        cx.notify();
    }

    pub(super) fn render_save_example(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let dialog = self.save_example.as_ref()?;
        let field = Field::new("Name", TextField::new(&dialog.name).accessible_label("Example name"))
            .hint(format!("Added to the {} response in the spec.", dialog.status))
            .error(dialog.error.clone());
        let cancel = Button::new("cancel-example", "Cancel")
            .on_click(cx.listener(|panel, _, _, cx| panel.close_save_example(cx)));
        let save = Button::new("confirm-example", "Save")
            .primary()
            .disabled(dialog.is_saving)
            .on_click(cx.listener(|panel, _, _, cx| panel.save_example(cx)));
        Some(
            Dialog::new("save-example-dialog", "Save as example")
                .width(440.)
                .on_close(cx.listener(|panel, _, _, cx| panel.close_save_example(cx)))
                .child(div().p(px(12.)).child(field))
                .footer(spacer())
                .footer(cancel)
                .footer(save),
        )
    }
}

fn saved_message(name: &str, hid_secrets: bool) -> String {
    let secrets = match hid_secrets {
        true => " Secret values were replaced with \u{201c}hidden\u{201d}.",
        false => "",
    };
    format!("Added the example \u{201c}{name}\u{201d} to the spec.{secrets} Save the spec to keep it.")
}

#[cfg(test)]
#[path = "../../../tests/screens/response/save_example.rs"]
mod tests;
