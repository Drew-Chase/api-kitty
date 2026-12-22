use gpui_kit::{Context, IntoElement, ParentElement, SharedString, Styled, div, px};
use kitten_spec::{Operation, SecurityKind, SecurityRequirement, SecurityScheme};
use kitten_ui::{pixel::PixelStyled, prelude::*};

use super::RequestPanel;
use super::summary::{chosen_requirement, readable_name, requirement_label, scheme_kind};
use crate::request::{ActiveServer, CredentialField, CredentialSlot, RequestDraft, credential_slots};

fn field_title(field: CredentialField) -> &'static str {
    match field {
        CredentialField::Token => "Token",
        CredentialField::Username => "Username",
        CredentialField::Password => "Password",
        CredentialField::Key => "Key",
    }
}

fn kind_hint(kind: &SecurityKind, scopes: &[String]) -> Option<String> {
    let token = match kind {
        SecurityKind::OAuth2 | SecurityKind::OpenIdConnect { .. } => "Paste an access token you already have.",
        SecurityKind::Other(_) => {
            return Some("API Kitten can't fill this in. Add the header it needs yourself.".into());
        }
        _ => return None,
    };
    if scopes.is_empty() {
        return Some(token.to_owned());
    }
    Some(format!("{token} It needs these scopes: {}.", scopes.join(", ")))
}

impl RequestPanel {
    pub(super) fn auth_tab(
        &self,
        operation: &Operation,
        draft: &RequestDraft,
        cx: &Context<Self>,
    ) -> gpui_kit::AnyElement {
        let Some((index, requirement)) = chosen_requirement(operation, draft.security_choice) else {
            return EmptyState::plain()
                .message("The spec asks for no auth on this endpoint.")
                .into_any_element();
        };
        let Some(server) = self.document.read(cx).active_server() else {
            return EmptyState::plain()
                .message("Credentials belong to a server, and this spec has none yet. Add a server first.")
                .into_any_element();
        };
        let schemes = requirement.iter().map(|needed| self.scheme(needed, &server, cx));
        let schemes: Vec<_> = schemes.collect();
        let page = div()
            .flex()
            .flex_col()
            .w_full()
            .children(self.security_choice(operation, index, cx))
            .child(self.values_heading(&server, cx))
            .children(self.not_kept_notice(cx))
            .children(schemes)
            .children(
                requirement
                    .is_empty()
                    .then(|| div().p(px(12.)).child(code("This choice sends no credentials.").wrap())),
            )
            .child(self.stays_local_notice(cx));
        kitten_ui::scroll::vertical("auth")
            .size_full()
            .child(page)
            .into_any_element()
    }

    fn security_choice(
        &self,
        operation: &Operation,
        selected: usize,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if operation.security.len() < 2 {
            return None;
        }
        let labels = operation
            .security
            .iter()
            .map(|requirement| requirement_label(requirement));
        let select = Select::new("security-choice", "Auth to use", Some(selected))
            .options(labels.collect::<Vec<_>>())
            .icon(Icon::Lock)
            .on_select(cx.listener(|panel, index: &usize, _, cx| {
                let index = *index;
                panel.edit(|draft| draft.security_choice = index, cx);
                panel.load_credentials(cx);
            }));
        Some(
            toolbar()
                .px(px(12.))
                .line_below(cx)
                .child(label("Use").color(cx.colors().muted))
                .child(select),
        )
    }

    fn values_heading(&self, server: &ActiveServer, cx: &Context<Self>) -> impl IntoElement + use<> {
        let address = server.secret_scope();
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .p(px(12.))
            .line_below(cx)
            .child(line().child(subheading("Your values")).child(Chip::local_only()))
            .child(
                note(format!("For {}: {address}", server.label))
                    .truncate()
                    .color(cx.colors().muted),
            )
    }

    fn scheme(&self, needed: &SecurityRequirement, server: &ActiveServer, cx: &Context<Self>) -> gpui_kit::AnyElement {
        let muted = cx.colors().muted;
        let document = self.document.read(cx);
        let mut schemes = document.outline().security_schemes.iter();
        let Some(scheme) = schemes.find(|scheme| scheme.name == needed.scheme) else {
            let text = format!("{} isn't described in the spec, so it can't be sent.", needed.scheme);
            return div().p(px(12.)).child(Notice::new(Icon::Warn, text)).into_any_element();
        };
        let slots = credential_slots(scheme, &server.secret_scope());
        let fields = slots.iter().filter_map(|slot| self.credential_field(slot, cx));
        let hint = kind_hint(&scheme.kind, &needed.scopes);
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(12.))
            .line_below(cx)
            .child(
                line()
                    .child(icon(Icon::Lock))
                    .child(code(scheme.name.clone()).bold().truncate())
                    .child(note(scheme_kind(&scheme.kind)).color(muted))
                    .child(spacer())
                    .children(self.still_missing(scheme, &slots, cx)),
            )
            .children(hint.map(|hint| note(hint).wrap().color(muted)))
            .children(fields)
            .into_any_element()
    }

    fn still_missing(
        &self,
        scheme: &SecurityScheme,
        slots: &[CredentialSlot],
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let vault = self.document.read(cx).vault().read(cx);
        let missing = slots.iter().filter(|slot| vault.get(slot).is_none());
        let missing: Vec<_> = missing.map(|slot| slot.field.key()).collect();
        if missing.is_empty() || matches!(scheme.kind, SecurityKind::Other(_)) {
            return None;
        }
        let text: SharedString = readable_name(&format!("{} not set", missing.join(" and "))).into();
        let warning = icon(Icon::Warn).color(cx.colors().client);
        Some(line().flex_none().child(warning).child(note(text)))
    }

    fn credential_field(&self, slot: &CredentialSlot, _: &Context<Self>) -> Option<Field> {
        let title = field_title(slot.field);
        let field = TextField::new(self.credentials.input(slot)?)
            .password()
            .accessible_label(format!("{title} for {}", slot.scheme));
        Some(Field::new(title, field))
    }

    fn not_kept_notice(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let document = self.document.read(cx);
        if document.vault().read(cx).keeps_secrets() {
            return None;
        }
        let text = match document.path() {
            None => "These values last until you close API Kitten. Save the spec to a file to keep them.",
            Some(_) => "These values last until you close API Kitten, because the system keychain can't be used.",
        };
        Some(div().p(px(12.)).line_below(cx).child(Notice::new(Icon::Warn, text)))
    }

    fn stays_local_notice(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let file = self.document.read(cx).file_name();
        let text = format!(
            "These values stay on this device. They are never written to {file}, even when you save an example."
        );
        div().p(px(12.)).child(Notice::local_only(text))
    }
}
