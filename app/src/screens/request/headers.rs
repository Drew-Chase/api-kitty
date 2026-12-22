use gpui_kit::{Context, ParentElement, Styled, div, px};
use kitten_spec::{Operation, ParameterLocation};
use kitten_ui::prelude::*;

use super::RequestPanel;
use super::fields::PairList;
use super::rows::table_page;
use super::summary::auth_header;
use crate::request::{BodyKind, RequestDraft, credential_slots, required_schemes};

const HEADERS: [ParameterLocation; 1] = [ParameterLocation::Header];

#[derive(Debug, PartialEq, Eq)]
struct AddedHeader {
    name: String,
    value: String,
    source: &'static str,
}

fn body_header(draft: &RequestDraft) -> Option<AddedHeader> {
    let content_type = draft.body.content_type.clone()?;
    let kind = BodyKind::of(&content_type);
    let is_sent = match kind {
        BodyKind::Text => !draft.body.text.is_empty(),
        BodyKind::File => draft.body.file.is_some(),
        BodyKind::UrlEncoded | BodyKind::Multipart => true,
    };
    is_sent.then(|| AddedHeader {
        name: "Content-Type".to_owned(),
        value: content_type,
        source: "From Body",
    })
}

fn sent_names(draft: &RequestDraft) -> impl Iterator<Item = &str> {
    let parameters = draft.parameters.iter();
    let parameters = parameters
        .filter(|parameter| parameter.enabled && parameter.location == ParameterLocation::Header)
        .map(|parameter| parameter.name.as_str());
    let pairs = draft
        .headers
        .iter()
        .filter(|pair| pair.enabled && !pair.name.is_empty());
    parameters.chain(pairs.map(|pair| pair.name.as_str()))
}

impl RequestPanel {
    pub(super) fn sent_header_count(&self, operation: &Operation, draft: &RequestDraft, cx: &Context<Self>) -> usize {
        sent_names(draft).count() + self.added_headers(operation, draft, cx).len()
    }

    fn added_headers(&self, operation: &Operation, draft: &RequestDraft, cx: &Context<Self>) -> Vec<AddedHeader> {
        let added = body_header(draft)
            .into_iter()
            .chain(self.auth_headers(operation, draft, cx));
        added
            .filter(|added| {
                let is_cookie = added.name == "Cookie";
                is_cookie || !sent_names(draft).any(|name| name.eq_ignore_ascii_case(&added.name))
            })
            .collect()
    }

    fn auth_headers(&self, operation: &Operation, draft: &RequestDraft, cx: &Context<Self>) -> Vec<AddedHeader> {
        let document = self.document.read(cx);
        let vault = document.vault().read(cx);
        let scope = document.active_server().map(|server| server.secret_scope());
        let schemes = required_schemes(operation, &document.outline().security_schemes, draft.security_choice);
        let headers = schemes.into_iter().filter_map(|scheme| {
            let slots = credential_slots(scheme, scope.as_deref().unwrap_or_default());
            let is_set = slots.iter().any(|slot| vault.get(slot).is_some());
            Some(AddedHeader {
                name: auth_header(scheme)?,
                value: if is_set { "••••••••" } else { "Not set" }.to_owned(),
                source: "From Auth",
            })
        });
        headers.collect()
    }

    pub(super) fn headers_tab(
        &self,
        operation: &Operation,
        draft: &RequestDraft,
        cx: &Context<Self>,
    ) -> gpui_kit::AnyElement {
        let muted = cx.colors().muted;
        let added = self.added_headers(operation, draft, cx).into_iter().enumerate();
        let added = added.map(|(index, header)| {
            let value = div().px(px(10.)).child(code(header.value).truncate().color(muted));
            KeyValueRow::new(("added-header", index), header.name, value).note(header.source)
        });
        let described = self.described_rows(operation, &HEADERS, draft, cx);
        let extra = self.pair_rows(PairList::Headers, draft, self.row_limit - described.len(), cx);
        let parameters = operation.parameters.iter();
        let total = parameters
            .filter(|parameter| parameter.location == ParameterLocation::Header)
            .count()
            + draft.headers.len();
        let more = self.show_more_button(total, cx);
        let add = self.add_pair_button("add-header", "Add header", PairList::Headers, cx);
        table_page(
            "headers",
            added.chain(described).chain(extra).collect::<Vec<_>>(),
            more.into_iter().chain([add]),
        )
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/request/headers.rs"]
mod tests;
