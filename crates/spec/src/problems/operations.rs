use std::collections::HashMap;

use serde_json::{Value, json};

use super::{Finding, Fix};
use crate::{
    Document, OpenApiVersion, ParameterLocation, Pointer,
    model::{OperationPlace, entries, flag, items, text_field, text_of},
    refactor::{path_parameter, template_parameters},
};

pub(super) fn check(document: &Document) -> Vec<Finding> {
    let places = document.operation_places();
    let mut findings = duplicate_ids(&places);
    for place in &places {
        findings.extend(check_responses(document, place));
        findings.extend(check_missing_404(place));
        findings.extend(check_path_parameters(document, place));
    }
    for list in parameter_lists(document, &places) {
        findings.extend(check_parameters(document, &list));
    }
    findings.extend(check_shared_parameters(document));
    findings
}

fn name_of(place: &OperationPlace) -> String {
    text_field(place.value, "operationId").unwrap_or_else(|| route_of(place))
}

fn route_of(place: &OperationPlace) -> String {
    format!("{} {}", place.method, place.path)
}

fn duplicate_ids(places: &[OperationPlace]) -> Vec<Finding> {
    let mut first_uses: HashMap<String, &OperationPlace> = HashMap::new();
    let mut findings = Vec::new();
    for place in places {
        let Some(id) = text_field(place.value, "operationId") else {
            continue;
        };
        match first_uses.get(&id) {
            Some(first) if first.pointer != place.pointer => {
                let message = format!("The operation ID {id} is already used by {}.", route_of(first));
                findings.push(Finding::error(place.pointer.child("operationId"), message));
            }
            Some(_) => {}
            None => {
                first_uses.insert(id, place);
            }
        }
    }
    findings
}

fn check_responses(document: &Document, place: &OperationPlace) -> Vec<Finding> {
    let at = place.pointer.child("responses");
    let Some(responses) = place.value.get("responses") else {
        let message = format!("{} has no responses.", name_of(place));
        let is_required = document.version() != Some(OpenApiVersion::V3_1);
        let finding = if is_required { Finding::error } else { Finding::warning };
        return vec![finding(at, message)];
    };
    entries(Some(responses))
        .filter(|(status, _)| !status.starts_with("x-"))
        .map(|(status, response)| (status, at.child(status), response))
        .filter(|(_, _, response)| response.get("$ref").is_none() && response.get("description").is_none())
        .map(|(status, at, _)| {
            let message = format!("The {status} response of {} needs a description.", name_of(place));
            Finding::error(at, message)
        })
        .collect()
}

fn check_missing_404(place: &OperationPlace) -> Option<Finding> {
    let responses = place.value.get("responses")?.as_object()?;
    let covers_404 = ["404", "4XX", "default"]
        .iter()
        .any(|status| responses.contains_key(*status));
    if covers_404 || template_parameters(place.path).next().is_none() {
        return None;
    }
    let message = format!("{} has no 404 response, but its path has a parameter.", name_of(place));
    let at = place.pointer.child("responses").child("404");
    let fix = Fix::add("Add 404", at, json!({ "description": "Not found" }));
    Some(Finding::warning(place.pointer.clone(), message).with_fix(Some(fix)))
}

fn check_path_parameters(document: &Document, place: &OperationPlace) -> Vec<Finding> {
    let declared = document.operation_parameters(place);
    let declared: Vec<_> = declared
        .iter()
        .filter(|parameter| parameter.location == ParameterLocation::Path)
        .collect();
    let is_declared = |name: &str| declared.iter().any(|parameter| parameter.name == name);
    let undeclared = template_parameters(place.path)
        .filter(|name| !is_declared(name))
        .filter(|_| !has_unreadable_parameter(document, place))
        .map(|name| undeclared_parameter(place, name));
    let is_in_path = |name: &str| template_parameters(place.path).any(|parameter| parameter == name);
    let unplaced = declared
        .iter()
        .filter(|parameter| !is_in_path(&parameter.name))
        .map(|parameter| {
            let message = format!(
                "The path {} has no {{{}}} for this parameter.",
                place.path, parameter.name
            );
            Finding::error(parameter.pointer.clone(), message)
        });
    undeclared.chain(unplaced).collect()
}

fn has_unreadable_parameter(document: &Document, place: &OperationPlace) -> bool {
    [&place.path_item, &place.pointer].into_iter().any(|owner| {
        let list = owner.child("parameters");
        let count = items(document.get(&list)).len();
        (0..count).any(|index| document.resolve(&list.child(index)).is_none())
    })
}

fn undeclared_parameter(place: &OperationPlace, name: &str) -> Finding {
    let message = format!("{} doesn't describe the path parameter {name}.", name_of(place));
    let list = place.pointer.child("parameters");
    let next = items(place.value.get("parameters")).len();
    let at = if next == 0 { list.child("-") } else { list.child(next) };
    let has_readable_list = place.value.get("parameters").is_none_or(Value::is_array);
    let fix = has_readable_list.then(|| Fix::add(format!("Add {name}"), at, path_parameter(name)));
    Finding::error(place.pointer.clone(), message).with_fix(fix)
}

fn parameter_lists(document: &Document, places: &[OperationPlace]) -> Vec<Pointer> {
    let paths = Pointer::root().child("paths");
    let shared = entries(document.value().get("paths")).map(|(path, _)| paths.child(path).child("parameters"));
    let own = places.iter().map(|place| place.pointer.child("parameters"));
    shared.chain(own).collect()
}

fn check_parameters(document: &Document, list: &Pointer) -> Vec<Finding> {
    items(document.get(list))
        .iter()
        .enumerate()
        .flat_map(|(index, parameter)| check_parameter(&list.child(index), parameter))
        .collect()
}

fn check_shared_parameters(document: &Document) -> Vec<Finding> {
    let parameters = Pointer::root().child("components").child("parameters");
    entries(document.get(&parameters))
        .flat_map(|(name, parameter)| check_parameter(&parameters.child(name), parameter))
        .collect()
}

fn check_parameter(at: &Pointer, parameter: &Value) -> Vec<Finding> {
    if parameter.get("$ref").is_some() {
        return Vec::new();
    }
    let name = text_field(parameter, "name");
    let label = match &name {
        Some(name) => format!("The parameter {name}"),
        None => "This parameter".to_owned(),
    };
    let missing_name = name
        .is_none()
        .then(|| Finding::error(at.clone(), "This parameter needs a name."));
    let location = parameter.get("in").map(text_of);
    let placement = match location.as_deref() {
        None => Some(Finding::error(
            at.clone(),
            format!("{label} needs an in: path, query, header or cookie."),
        )),
        Some(written) => match ParameterLocation::from_key(written) {
            Some(ParameterLocation::Path) if !flag(parameter, "required") => Some(optional_path(at, parameter, &label)),
            Some(_) => None,
            None => {
                let message = format!("{label} can't be in {written}. Use path, query, header or cookie.");
                Some(Finding::error(at.child("in"), message))
            }
        },
    };
    missing_name.into_iter().chain(placement).collect()
}

fn optional_path(at: &Pointer, parameter: &Value, label: &str) -> Finding {
    let required = at.child("required");
    let fix = match parameter.get("required") {
        Some(written) => Fix::replace("Make required", required, written, true),
        None => Fix::add("Make required", required, Value::Bool(true)),
    };
    let message = format!("{label} is in the path, so it has to be required.");
    Finding::error(at.clone(), message).with_fix(Some(fix))
}
