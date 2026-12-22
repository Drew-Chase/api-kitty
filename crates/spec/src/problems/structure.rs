use serde_json::Value;

use super::Finding;
use crate::{
    Document, OpenApiVersion, Pointer,
    model::{entries, text_of},
};

pub(super) fn check(document: &Document) -> Vec<Finding> {
    let root = document.value();
    if !root.is_object() && !root.is_null() {
        return vec![Finding::error(
            Pointer::root(),
            "An OpenAPI file has to hold an object, starting with openapi.",
        )];
    }
    if root.get("swagger").is_some() {
        let message = "This is a Swagger 2 file. Convert it to OpenAPI 3 to use it here.";
        return vec![Finding::error(Pointer::root().child("swagger"), message)];
    }
    let mut findings = Vec::new();
    findings.extend(check_version(document));
    findings.extend(check_info(root));
    findings.extend(check_contents(document));
    findings.extend(check_path_names(root));
    findings
}

fn check_version(document: &Document) -> Option<Finding> {
    let at = Pointer::root().child("openapi");
    match document.get(&at) {
        None => Some(Finding::error(at, "The spec needs an openapi version, such as 3.1.0.")),
        Some(written) if document.version().is_none() => {
            let written = text_of(written);
            let message = format!("API Kitten can't read OpenAPI {written}. Use 3.0 or 3.1.");
            Some(Finding::error(at, message))
        }
        Some(_) => None,
    }
}

fn check_info(root: &Value) -> Vec<Finding> {
    let at = Pointer::root().child("info");
    let Some(info) = root.get("info") else {
        return vec![Finding::error(
            at,
            "The spec needs an info section with a title and a version.",
        )];
    };
    ["title", "version"]
        .into_iter()
        .filter(|field| info.get(field).is_none_or(Value::is_null))
        .map(|field| Finding::error(at.child(field), format!("The info section needs a {field}.")))
        .collect()
}

fn check_contents(document: &Document) -> Option<Finding> {
    let has = |name| document.value().get(name).is_some();
    let message = match document.version()? {
        OpenApiVersion::V3_0 if !has("paths") => "The spec needs a paths section.",
        OpenApiVersion::V3_1 if !has("paths") && !has("components") && !has("webhooks") => {
            "The spec needs at least one of paths, components or webhooks."
        }
        _ => return None,
    };
    Some(Finding::error(Pointer::root().child("paths"), message))
}

fn check_path_names(root: &Value) -> Vec<Finding> {
    let paths = Pointer::root().child("paths");
    entries(root.get("paths"))
        .filter(|(path, _)| !path.starts_with('/') && !path.starts_with("x-"))
        .map(|(path, _)| Finding::error(paths.child(path), format!("The path {path} has to start with /.")))
        .collect()
}
