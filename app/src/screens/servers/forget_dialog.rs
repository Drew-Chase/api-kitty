use gpui_kit::{
    AnyElement, Context, DismissEvent, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled, Subscription,
    Window, div, px,
};
use kitten_ui::prelude::*;

use super::local_data::{forget, reachable_rows};
use super::values::ValueRow;
use crate::state::{DocumentEvent, OpenDocument, VaultEvent};

const MAX_LISTED_SECRETS: usize = 30;

pub struct ForgetDialog {
    document: Entity<OpenDocument>,
    rows: Vec<ValueRow>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<DismissEvent> for ForgetDialog {}

impl ForgetDialog {
    pub fn new(document: Entity<OpenDocument>, cx: &mut Context<Self>) -> Self {
        let vault = document.read(cx).vault().clone();
        let rows = reachable_rows(document.read(cx));
        let slots = rows.iter().map(|row| row.slot.clone()).collect();
        let subscriptions = [
            cx.subscribe(&vault, |_, _, _: &VaultEvent, cx| cx.notify()),
            cx.subscribe(&document, |_, _, event, cx| {
                if *event == DocumentEvent::HistoryChanged {
                    cx.notify();
                }
            }),
        ];
        vault.update(cx, |vault, cx| vault.load(slots, cx));
        Self {
            document,
            rows,
            _subscriptions: subscriptions,
        }
    }

    pub fn deletions(&self, cx: &Context<Self>) -> Vec<String> {
        let document = self.document.read(cx);
        let vault = document.vault().read(cx);
        let saved: Vec<_> = self
            .rows
            .iter()
            .filter(|row| vault.get(&row.slot).is_some())
            .map(|row| format!("Saved value: {}", row.accessible_label()))
            .collect();
        let hidden = saved.len().saturating_sub(MAX_LISTED_SECRETS);
        let mut lines: Vec<_> = saved.into_iter().take(MAX_LISTED_SECRETS).collect();
        if hidden > 0 {
            lines.push(format!("And {hidden} more saved values"));
        }
        lines.push(match document.history().len() {
            1 => "1 sent request in the history".to_owned(),
            count => format!("{count} sent requests in the history"),
        });
        lines.push("The values you typed into requests".to_owned());
        lines.push("Your chosen server, server variables and custom server".to_owned());
        lines
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        forget(&self.document, cx);
        cx.emit(DismissEvent);
    }

    fn list(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let lines = self.deletions(cx).into_iter();
        lines
            .map(|text| code(format!("- {text}")).wrap().into_any_element())
            .collect()
    }
}

impl Render for ForgetDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let file = self.document.read(cx).file_name();
        let kept = format!(
            "{file} is not changed. Values saved for server addresses or schemes that are no longer in the spec stay on this computer."
        );
        Dialog::new("forget-local-data", "Forget local data?")
            .width(520.)
            .on_close(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(16.))
                    .child(code("This deletes from this computer, and can't be undone:").wrap())
                    .children(self.list(cx))
                    .child(note(kept).wrap().color(cx.colors().muted)),
            )
            .footer(spacer())
            .footer(Button::new("keep", "Cancel").on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))))
            .footer(
                Button::new("forget", "Forget local data")
                    .danger()
                    .icon(Icon::Trash)
                    .on_click(cx.listener(|dialog, _, _, cx| dialog.confirm(cx))),
            )
    }
}
