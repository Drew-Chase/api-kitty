use std::sync::Arc;

use kitten_http::{RequestOptions, Secret, to_curl};
use kitten_spec::Operation;

use crate::request::{
    BodyDraft, FieldDraft, FormFieldDraft, FormValue, ParameterDraft, Redactor, RequestDraft, RequestPlan,
    auth_entries, credential_slots, required_schemes,
};
use crate::state::Snapshot;

const PLACEHOLDER: &str = "YOUR_VALUE";

pub(super) struct CurlSource {
    pub snapshot: Arc<Snapshot>,
    pub operation: Operation,
    pub draft: RequestDraft,
    pub address: Option<String>,
    pub options: RequestOptions,
    pub secrets: Vec<Secret>,
}

pub(super) fn curl_command(source: CurlSource) -> Result<String, String> {
    let redactor = Redactor::new(&source.secrets);
    let schemes = &source.snapshot.outline.security_schemes;
    let schemes = required_schemes(&source.operation, schemes, source.draft.security_choice);
    let slots = schemes.iter().flat_map(|scheme| credential_slots(scheme, ""));
    let placeholders = slots.map(|slot| (slot, Secret::new(PLACEHOLDER.to_owned()))).collect();
    let plan = RequestPlan {
        auth: auth_entries(&schemes, "", &placeholders),
        draft: with_placeholders(&source.draft, &redactor),
        snapshot: Arc::clone(&source.snapshot),
        operation: source.operation,
        address: source.address,
        options: source.options,
    };
    match plan.build() {
        Ok(request) => Ok(redactor.hide(&to_curl(&request))),
        Err(error) => Err(redactor.hide(&error.to_string())),
    }
}

fn with_placeholders(draft: &RequestDraft, redactor: &Redactor) -> RequestDraft {
    let clean = redactor.draft(draft).draft;
    let parameters = draft.parameters.iter().zip(clean.parameters);
    RequestDraft {
        parameters: parameters
            .map(|(typed, clean)| ParameterDraft {
                value: placeholder(&typed.value, clean.value),
                ..clean
            })
            .collect(),
        extra_query: pairs(&draft.extra_query, clean.extra_query),
        headers: pairs(&draft.headers, clean.headers),
        body: BodyDraft {
            text: match clean.body.text.is_empty() {
                true => placeholder(&draft.body.text, clean.body.text),
                false => clean.body.text,
            },
            fields: form_fields(&draft.body.fields, clean.body.fields),
            ..clean.body
        },
        security_choice: draft.security_choice,
    }
}

fn placeholder(typed: &str, clean: String) -> String {
    if typed == clean { clean } else { PLACEHOLDER.to_owned() }
}

fn pairs(typed: &[FieldDraft], clean: Vec<FieldDraft>) -> Vec<FieldDraft> {
    let pairs = typed.iter().zip(clean);
    pairs
        .map(|(typed, clean)| FieldDraft {
            value: placeholder(&typed.value, clean.value),
            ..clean
        })
        .collect()
}

fn form_fields(typed: &[FormFieldDraft], clean: Vec<FormFieldDraft>) -> Vec<FormFieldDraft> {
    let fields = typed.iter().zip(clean);
    fields
        .map(|(typed, clean)| FormFieldDraft {
            value: match (&typed.value, clean.value) {
                (FormValue::Text(typed), FormValue::Text(clean)) => FormValue::Text(placeholder(typed, clean)),
                (_, value) => value,
            },
            ..clean
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/screens/request/curl.rs"]
mod tests;
