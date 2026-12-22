use gpui_kit::{Context, Focusable, KeyDownEvent, Window};
use kitten_storage::Uuid;

use super::HistoryPanel;
use crate::request::find_sent_operation;
use crate::state::{OperationKey, Resend, View};

const PAGE: usize = 10;

impl HistoryPanel {
    pub(super) fn open_entry(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let Some(document) = self.document.clone() else { return };
        self.cursor = Some(id);
        cx.notify();
        let found = {
            let document = document.read(cx);
            let entry = document.history().iter().find(|entry| entry.id == id);
            entry.map(|entry| {
                let operations = &document.outline().operations;
                find_sent_operation(operations, &entry.method, &entry.path)
                    .map(|found| OperationKey::of(found.operation))
                    .ok_or_else(|| format!("{} {} is no longer in the spec.", entry.method, entry.path))
            })
        };
        match found {
            Some(Ok(key)) => document.update(cx, |document, cx| document.open_operation(key, cx)),
            Some(Err(message)) => self
                .state
                .workspace
                .update(cx, |workspace, cx| workspace.notify_info(message, cx)),
            None => {}
        }
    }

    pub(super) fn send_again(&mut self, id: Uuid, cx: &mut Context<Self>) {
        let Some(document) = self.document.clone() else { return };
        self.cursor = Some(id);
        let outcome = document.update(cx, |document, cx| document.resend(id, cx));
        self.state.workspace.update(cx, |workspace, cx| {
            if outcome != Resend::NotInSpec {
                workspace.show_view(View::Send, cx);
            }
            match outcome {
                Resend::Sent => {}
                Resend::NeedsReview => workspace.notify_info(
                    "Not sent yet. Some values weren't kept in history, so check the request and send it.",
                    cx,
                ),
                Resend::NotInSpec => {
                    workspace.notify_error("This endpoint is no longer in the spec, so it can't be sent again.", cx)
                }
            }
        });
        cx.notify();
    }

    pub(super) fn show_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_filtering = true;
        self.filter.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    pub(super) fn hide_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_filtering = false;
        self.filter.update(cx, |filter, cx| filter.set_value("", window, cx));
        self.focus.focus(window, cx);
        self.refresh(cx);
    }

    pub(super) fn ask_to_clear(&mut self, cx: &mut Context<Self>) {
        self.confirming_clear = self.entry_count(cx) > 0;
        cx.notify();
    }

    pub(super) fn keep_history(&mut self, cx: &mut Context<Self>) {
        self.confirming_clear = false;
        cx.notify();
    }

    pub(super) fn clear_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirming_clear = false;
        if let Some(document) = self.document.clone() {
            document.update(cx, |document, cx| document.clear_history(cx));
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn on_panel_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "f" && event.keystroke.modifiers.secondary(cx) {
            self.show_filter(window, cx);
            cx.stop_propagation();
        }
    }

    pub(super) fn on_list_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() || self.shown.is_empty() {
            return;
        }
        let last = self.shown.len() - 1;
        let at = self.cursor_position(cx);
        match event.keystroke.key.as_str() {
            "down" => self.move_cursor(at.map_or(0, |at| (at + 1).min(last)), cx),
            "up" => self.move_cursor(at.map_or(0, |at| at.saturating_sub(1)), cx),
            "pagedown" => self.move_cursor(at.map_or(0, |at| (at + PAGE).min(last)), cx),
            "pageup" => self.move_cursor(at.map_or(0, |at| at.saturating_sub(PAGE)), cx),
            "home" => self.move_cursor(0, cx),
            "end" => self.move_cursor(last, cx),
            "enter" | "space" => {
                if let Some(id) = self.cursor {
                    self.open_entry(id, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}
