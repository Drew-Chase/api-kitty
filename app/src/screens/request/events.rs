use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{AppContext, ClipboardItem, Context, Entity, FocusHandle, Focusable, Subscription, Window};
use kitten_spec::ParameterLocation;

use super::body_check::{BodyCheck, check_body};
use super::curl::{CurlSource, curl_command};
use super::fields::{FieldId, Wanted};
use super::summary::{MissingPathValues, shown_path};
use super::{RequestPanel, RequestTab};
use crate::commands::{CancelRequest, SendRequest};
use crate::request::CredentialSlot;
use crate::state::{AppState, DocumentEvent, OpenDocument, RequestSession, SessionEvent, VaultEvent};

const CHECK_DELAY: Duration = Duration::from_millis(300);

impl RequestPanel {
    pub(super) fn subscribe(
        document: &Entity<OpenDocument>,
        session: &Entity<RequestSession>,
        focus: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        let vault = document.read(cx).vault().clone();
        vec![
            cx.subscribe_in(session, window, Self::on_session_event),
            cx.subscribe_in(document, window, Self::on_document_event),
            cx.subscribe_in(&vault, window, |panel, _, event, window, cx| {
                if *event == VaultEvent::Changed {
                    panel.sync(window, cx);
                    cx.notify();
                }
            }),
            cx.on_focus_in(focus, window, |panel, _, cx| panel.make_active(cx)),
        ]
    }

    fn on_session_event(
        &mut self,
        _: &Entity<RequestSession>,
        event: &SessionEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SessionEvent::DraftEdited => {
                self.sync(window, cx);
                self.check_body_soon(cx);
            }
            SessionEvent::DraftReplaced => {
                self.sync(window, cx);
                self.check_body_now(cx);
            }
            SessionEvent::ExchangeChanged => {}
        }
        cx.notify();
    }

    fn on_document_event(
        &mut self,
        _: &Entity<OpenDocument>,
        event: &DocumentEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            DocumentEvent::Changed(_) => {
                self.sync(window, cx);
                self.check_body_soon(cx);
                self.redraw_tab(cx);
            }
            DocumentEvent::ServerChanged => self.sync(window, cx),
            DocumentEvent::Saved => {}
            _ => return,
        }
        self.load_credentials(cx);
        cx.notify();
    }

    fn redraw_tab(&self, cx: &mut Context<Self>) {
        let group = self.group.clone();
        cx.defer(move |cx| {
            if let Some(group) = group.and_then(|group| group.upgrade()) {
                group.update(cx, |_, cx| cx.notify());
            }
        });
    }

    fn make_active(&self, cx: &mut Context<Self>) {
        let key = self.key(cx).clone();
        self.document.update(cx, |document, cx| {
            if document.open_operations().contains(&key) {
                document.open_operation(key, cx);
            }
        });
    }

    pub(super) fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = shown_path(&self.key(cx).path, self.draft(cx));
        self.address.update(cx, |address, cx| {
            if *address.value() != *path {
                address.set_value(path, window, cx);
            }
        });
        let tab = self.tab(cx);
        let wanted = match (self.operation(cx), self.draft(cx)) {
            (Some(operation), Some(draft)) => self.wanted_fields(tab, operation, draft),
            _ => return,
        };
        self.fields.show(wanted, Self::on_typed, window, cx);
        let credentials = match tab {
            RequestTab::Auth => self.wanted_credentials(cx),
            _ => Vec::new(),
        };
        self.credentials
            .show(credentials, Self::on_credential_typed, window, cx);
        self.sync_editor(window, cx);
    }

    fn on_typed(&mut self, id: &FieldId, text: String, cx: &mut Context<Self>) {
        self.fields.typed(id, &text);
        let is_known = self.draft(cx).and_then(|draft| id.read(draft)).as_ref() == Some(&text);
        if !is_known {
            self.edit(|draft| id.write(draft, text), cx);
        }
    }

    fn on_credential_typed(&mut self, slot: &CredentialSlot, text: String, cx: &mut Context<Self>) {
        self.credentials.typed(slot, &text);
        let vault = self.document.read(cx).vault().clone();
        let known = vault.read(cx).get(slot).map_or("", |secret| secret.expose());
        if known != text {
            vault.update(cx, |vault, cx| vault.set(slot.clone(), text, cx));
        }
    }

    fn wanted_credentials(&self, cx: &Context<Self>) -> Vec<Wanted<CredentialSlot>> {
        let vault = self.document.read(cx).vault().read(cx);
        let slots = self.credential_slots(cx).into_iter();
        slots
            .map(|slot| Wanted {
                text: vault
                    .get(&slot)
                    .map_or_else(String::new, |secret| secret.expose().to_owned()),
                key: slot,
                masked: true,
            })
            .collect()
    }

    pub(super) fn credential_slots(&self, cx: &Context<Self>) -> Vec<CredentialSlot> {
        let document = self.document.read(cx);
        let choice = self.draft(cx).map_or(0, |draft| draft.security_choice);
        match document.active_server() {
            Some(_) => document.needed_credentials(self.key(cx), choice),
            None => Vec::new(),
        }
    }

    pub(super) fn load_credentials(&self, cx: &mut Context<Self>) {
        if !matches!(self.tab(cx), RequestTab::Auth | RequestTab::Headers) {
            return;
        }
        let slots = self.credential_slots(cx);
        let vault = self.document.read(cx).vault().clone();
        vault.update(cx, |vault, cx| vault.load(slots, cx));
    }

    pub(super) fn on_send(&mut self, _: &SendRequest, window: &mut Window, cx: &mut Context<Self>) {
        let missing = match (self.operation(cx), self.draft(cx)) {
            (None, _) => return,
            (Some(operation), Some(draft)) => MissingPathValues::of(operation, draft),
            (Some(_), None) => return self.send(cx),
        };
        if missing.is_empty() {
            self.send(cx);
        } else {
            self.show_missing_value(&missing, window, cx);
        }
    }

    fn send(&self, cx: &mut Context<Self>) {
        self.make_active(cx);
        let key = self.key(cx).clone();
        self.document.update(cx, |document, cx| document.send(&key, cx));
    }

    pub(super) fn on_cancel(&mut self, _: &CancelRequest, _: &mut Window, cx: &mut Context<Self>) {
        let key = self.key(cx).clone();
        self.document.update(cx, |document, cx| document.cancel(&key, cx));
    }

    pub(super) fn show_missing_value(
        &mut self,
        missing: &MissingPathValues,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_tab(RequestTab::Params, window, cx);
        let first = missing.to_fill.first().cloned();
        let field = first.map(|name| FieldId::Parameter(ParameterLocation::Path, name));
        if let Some(input) = field.and_then(|field| self.fields.input(&field).cloned()) {
            input.focus_handle(cx).focus(window, cx);
        }
    }

    pub(super) fn check_body_now(&mut self, cx: &mut Context<Self>) {
        self.check_body_after(Duration::ZERO, cx);
    }

    pub(super) fn check_body_soon(&mut self, cx: &mut Context<Self>) {
        self.check_body_after(CHECK_DELAY, cx);
    }

    fn check_body_after(&mut self, delay: Duration, cx: &mut Context<Self>) {
        if self.tab(cx) != RequestTab::Body {
            self.checking = None;
            return;
        }
        self.checking = Some(cx.spawn(async move |panel, cx| {
            if !delay.is_zero() {
                cx.background_executor().timer(delay).await;
            }
            let checking = panel.update(cx, |panel, cx| {
                let operation = panel.operation(cx)?.clone();
                let body = panel.draft(cx)?.body.clone();
                let snapshot = Arc::clone(panel.document.read(cx).snapshot());
                Some(cx.background_spawn(async move { check_body(&snapshot, &operation, &body) }))
            });
            let check = match checking {
                Ok(Some(checking)) => checking.await,
                _ => BodyCheck::default(),
            };
            let _ = panel.update(cx, |panel, cx| {
                panel.check = check;
                cx.notify();
            });
        }));
    }

    pub(super) fn reset(&mut self, cx: &mut Context<Self>) {
        self.other_bodies.clear();
        let key = self.key(cx).clone();
        self.document.update(cx, |document, cx| document.reset_draft(&key, cx));
    }

    pub(super) fn copy_as_curl(&self, cx: &mut Context<Self>) {
        let (Some(operation), Some(draft)) = (self.operation(cx).cloned(), self.draft(cx).cloned()) else {
            return;
        };
        let state = AppState::global(cx).clone();
        let document = self.document.read(cx);
        let vault = document.vault().read(cx);
        let slots = document.credential_slots();
        let source = CurlSource {
            snapshot: Arc::clone(document.snapshot()),
            operation,
            draft,
            address: document.active_server().map(|server| server.address),
            options: state.settings.read(cx).request_options(),
            secrets: slots.iter().filter_map(|slot| vault.get(slot).cloned()).collect(),
        };
        let writing = cx.background_spawn(async move { curl_command(source) });
        cx.spawn(async move |_, cx| {
            let written = writing.await;
            cx.update(|cx| match written {
                Ok(command) => {
                    cx.write_to_clipboard(ClipboardItem::new_string(command));
                    let message = "Copied. Secrets were left out, so add your own before you run it.";
                    state
                        .workspace
                        .update(cx, |workspace, cx| workspace.notify_info(message, cx));
                }
                Err(error) => {
                    let message = format!("The request can't be copied yet. {error}");
                    state
                        .workspace
                        .update(cx, |workspace, cx| workspace.notify_error(message, cx));
                }
            });
        })
        .detach();
    }
}
