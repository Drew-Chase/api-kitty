use std::collections::HashSet;

use kitten_spec::SecurityScheme;

use crate::request::{ActiveServer, CredentialField, CredentialSlot, credential_slots};
use crate::state::OpenDocument;

pub const MAX_VALUE_ROWS: usize = 500;

pub struct ValueRow {
    pub slot: CredentialSlot,
    pub server: String,
}

impl ValueRow {
    pub fn scheme_title(&self) -> String {
        match self.slot.field {
            CredentialField::Username | CredentialField::Password => {
                format!("{} {}", self.slot.scheme, self.slot.field.key())
            }
            CredentialField::Token | CredentialField::Key => self.slot.scheme.clone(),
        }
    }

    pub fn accessible_label(&self) -> String {
        format!("{} for {}", self.scheme_title(), self.server)
    }
}

pub fn value_rows(schemes: &[SecurityScheme], servers: &[ActiveServer], limit: usize) -> Vec<ValueRow> {
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    for scheme in schemes {
        for server in servers {
            for slot in credential_slots(scheme, &server.secret_scope()) {
                if rows.len() == limit {
                    return rows;
                }
                if seen.insert(slot.clone()) {
                    rows.push(ValueRow {
                        slot,
                        server: server.label.clone(),
                    });
                }
            }
        }
    }
    rows
}

pub fn servers_active_first(document: &OpenDocument) -> Vec<ActiveServer> {
    let active = document.active_server();
    let others = document.servers().into_iter();
    let others: Vec<_> = others.filter(|server| Some(server) != active.as_ref()).collect();
    active.into_iter().chain(others).collect()
}

#[cfg(test)]
#[path = "../../../tests/screens/servers/values.rs"]
mod tests;
