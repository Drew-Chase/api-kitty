use gpui_kit::{App, Entity};

use super::values::{ValueRow, servers_active_first, value_rows};
use crate::request::{ActiveServer, CredentialSlot, ServerSelection};
use crate::state::OpenDocument;

const MAX_ADDRESSES_PER_SERVER: usize = 32;
const MAX_FORGOTTEN_VALUES: usize = 5000;

pub fn reachable_rows(document: &OpenDocument) -> Vec<ValueRow> {
    let mut servers = servers_active_first(document);
    let selection = document.server_selection();
    for server in &document.outline().servers {
        servers.extend(every_address(selection, server));
    }
    servers.extend(selection.custom_url.as_ref().map(|url| ActiveServer {
        template: url.clone(),
        address: url.clone(),
        label: "Custom".to_owned(),
        is_custom: true,
    }));
    value_rows(&document.outline().security_schemes, &servers, MAX_FORGOTTEN_VALUES)
}

fn every_address(selection: &ServerSelection, server: &kitten_spec::Server) -> Vec<ActiveServer> {
    let mut selections = vec![selection.clone()];
    for variable in &server.variables {
        let mut next = Vec::new();
        for chosen in &selections {
            for value in &variable.allowed {
                if next.len() == MAX_ADDRESSES_PER_SERVER {
                    break;
                }
                let mut chosen = chosen.clone();
                let values = chosen.variables.entry(server.url.clone()).or_default();
                values.insert(variable.name.clone(), value.clone());
                next.push(chosen);
            }
        }
        if !next.is_empty() {
            selections = next;
        }
    }
    selections.iter().map(|chosen| chosen.describe(server)).collect()
}

pub fn forget(document: &Entity<OpenDocument>, cx: &mut App) {
    let slots: Vec<CredentialSlot> = {
        let document = document.read(cx);
        reachable_rows(document).into_iter().map(|row| row.slot).collect()
    };
    let vault = document.read(cx).vault().clone();
    vault.update(cx, |vault, cx| vault.clear(slots, cx));
    document.update(cx, |document, cx| document.forget_local_data(cx));
}

#[cfg(test)]
#[path = "../../../tests/screens/servers/local_data.rs"]
mod tests;
