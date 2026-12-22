use kitten_spec::{Method, ParameterLocation};

use super::{ParameterDraft, RequestDraft};
use crate::request::prefill;
use crate::support::{SPEC, operation, spec};

fn fresh() -> RequestDraft {
    let spec = spec(SPEC);
    prefill(&spec, &operation(&spec, Method::Get, "/cats/{catId}"))
}

#[test]
fn survives_being_stored() {
    let draft = fresh();
    let text = serde_json::to_string(&draft).unwrap();
    assert!(serde_json::from_str::<RequestDraft>(&text).unwrap() == draft);
}

#[test]
fn typed_values_stay_when_the_spec_changes() {
    let mut draft = fresh();
    draft.parameter_mut(ParameterLocation::Path, "catId").unwrap().value = "cat_biscuit".to_owned();
    let mut changed = fresh();
    changed.parameters.retain(|parameter| parameter.name != "include");
    changed.parameters.push(ParameterDraft {
        name: "locale".to_owned(),
        location: ParameterLocation::Query,
        value: "en".to_owned(),
        enabled: false,
        sensitive: false,
    });

    let draft = draft.following_spec(changed);

    assert_eq!(
        draft.parameter(ParameterLocation::Path, "catId").unwrap().value,
        "cat_biscuit"
    );
    assert!(draft.parameter(ParameterLocation::Query, "include").is_none());
    assert_eq!(draft.parameter(ParameterLocation::Query, "locale").unwrap().value, "en");
}
