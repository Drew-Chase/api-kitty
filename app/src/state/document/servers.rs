use gpui_kit::Context;

use super::{DocumentEvent, OpenDocument};
use crate::request::{ActiveServer, CredentialSlot, ServerSelection, credential_slots};

impl OpenDocument {
    pub fn server_selection(&self) -> &ServerSelection {
        &self.server
    }

    pub fn active_server(&self) -> Option<ActiveServer> {
        self.server.active(&self.outline().servers)
    }

    pub fn servers(&self) -> Vec<ActiveServer> {
        let servers = self.outline().servers.iter();
        servers.map(|server| self.server.describe(server)).collect()
    }

    pub fn choose_server(&mut self, template: impl Into<String>, cx: &mut Context<Self>) {
        self.server.url = Some(template.into());
        self.server.uses_custom = false;
        self.server_changed(cx);
    }

    pub fn use_custom_server(&mut self, url: impl Into<String>, cx: &mut Context<Self>) {
        self.server.custom_url = Some(url.into());
        self.server.uses_custom = true;
        self.server_changed(cx);
    }

    pub fn set_server_variable(
        &mut self,
        template: &str,
        name: impl Into<String>,
        value: impl Into<String>,
        cx: &mut Context<Self>,
    ) {
        let values = self.server.variables.entry(template.to_owned()).or_default();
        values.insert(name.into(), value.into());
        self.server_changed(cx);
    }

    pub(super) fn server_changed(&mut self, cx: &mut Context<Self>) {
        self.save_drafts_soon(cx);
        self.announce(DocumentEvent::ServerChanged, cx);
    }

    pub fn credential_slots(&self) -> Vec<CredentialSlot> {
        let mut servers = self.servers();
        servers.extend(self.active_server().filter(|server| server.is_custom));
        let schemes = &self.outline().security_schemes;
        servers
            .iter()
            .flat_map(|server| {
                let scope = server.secret_scope();
                schemes.iter().flat_map(move |scheme| credential_slots(scheme, &scope))
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../../tests/state/document/servers.rs"]
mod tests;
