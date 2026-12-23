use std::collections::HashSet;

use gpui_kit::{
    AnyElement, Context, DismissEvent, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled, Subscription,
    Window, div, px,
};
use kitten_ui::prelude::*;

use super::values::{ValueRow, servers_active_first};
use crate::request::CredentialSlot;
use crate::state::{DocumentEvent, OpenDocument, VaultEvent};

const MAX_LISTED_SECRETS: usize = 30;

pub struct ForgetDialog {
    document: Entity<OpenDocument>,
    indexed: Option<Result<Vec<CredentialSlot>, String>>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<DismissEvent> for ForgetDialog {}

impl ForgetDialog {
    pub fn new(document: Entity<OpenDocument>, cx: &mut Context<Self>) -> Self {
        let vault = document.read(cx).vault().clone();
        let slots = document.read(cx).reachable_slots();
        let subscriptions = [
            cx.subscribe(&vault, |_, _, _: &VaultEvent, cx| cx.notify()),
            cx.subscribe(&document, |_, _, event, cx| {
                if *event == DocumentEvent::HistoryChanged {
                    cx.notify();
                }
            }),
        ];
        let indexed = vault.update(cx, |vault, cx| {
            vault.load(slots, cx);
            vault.indexed_slots(cx)
        });
        cx.spawn(async move |dialog, cx| {
            let indexed = indexed.await;
            let _ = dialog.update(cx, |dialog, cx| {
                dialog.indexed = Some(indexed);
                cx.notify();
            });
        })
        .detach();
        Self {
            document,
            indexed: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn deletions(&self, cx: &Context<Self>) -> Vec<String> {
        let document = self.document.read(cx);
        let mut lines = self.secret_lines(cx);
        let hidden = lines.len().saturating_sub(MAX_LISTED_SECRETS);
        lines.truncate(MAX_LISTED_SECRETS);
        if hidden > 0 {
            lines.push(format!("And {hidden} more saved values"));
        }
        if let Some(Err(error)) = &self.indexed {
            lines.push(error.clone());
        }
        lines.push(match document.history().len() {
            1 => "1 sent request in the history".to_owned(),
            count => format!("{count} sent requests in the history"),
        });
        lines.push("The values you typed into requests".to_owned());
        lines.push("Your chosen server, server variables and custom server".to_owned());
        lines
    }

    fn secret_lines(&self, cx: &Context<Self>) -> Vec<String> {
        let document = self.document.read(cx);
        let indexed = self.indexed.iter().flatten().flatten();
        let slots: HashSet<_> = indexed.chain(document.vault().read(cx).filled_slots()).collect();
        let servers = servers_active_first(document);
        let custom = document.server_selection().custom_url.as_deref();
        let mut lines: Vec<_> = slots
            .into_iter()
            .map(|slot| {
                let known = servers.iter().find(|server| server.secret_scope() == slot.server);
                let server = match known {
                    Some(server) => server.label.clone(),
                    None if custom.is_some_and(|url| url.trim_end_matches('/') == slot.server) => "Custom".to_owned(),
                    None => slot.server.clone(),
                };
                let row = ValueRow {
                    slot: slot.clone(),
                    server,
                };
                format!("Saved value: {}", row.accessible_label())
            })
            .collect();
        lines.sort();
        lines
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        self.document.update(cx, |document, cx| document.forget_local_data(cx));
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
        let file = self.document.read(cx).display_name();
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
                    .child(note(format!("{file} is not changed.")).wrap().color(cx.colors().muted)),
            )
            .footer(spacer())
            .footer(Button::new("keep", "Cancel").on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))))
            .footer(
                Button::new("forget", "Forget local data")
                    .danger()
                    .icon(Icon::Trash)
                    .disabled(self.indexed.is_none())
                    .on_click(cx.listener(|dialog, _, _, cx| dialog.confirm(cx))),
            )
    }
}
