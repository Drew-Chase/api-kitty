use std::path::PathBuf;

use kitten_contract::{Dialect, validate};
use kitten_spec::{Document, Format, Severity};
use serde_json::Value;

use crate::{Imported, Loaded, Origin, collection::Collection, convert::convert, load};

pub fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

pub fn open(origin: Origin) -> Vec<Loaded> {
    load(&origin).unwrap_or_else(|error| panic!("{error}"))
}

pub fn import(loaded: &Loaded) -> Imported {
    let imported = loaded.convert(Format::Yaml).unwrap_or_else(|error| panic!("{error}"));
    check(&imported);
    imported
}

pub fn import_collection(collection: &Collection) -> Imported {
    let imported = convert(collection, Format::Yaml).unwrap_or_else(|error| panic!("{error}"));
    check(&imported);
    imported
}

fn check(imported: &Imported) {
    let text = imported.document.text();
    let errors: Vec<_> = imported
        .document
        .problems()
        .into_iter()
        .filter(|problem| problem.severity == Severity::Error)
        .collect();
    assert!(errors.is_empty(), "{errors:#?}\n{text}");
    assert!(!text.contains("PLANTED"), "{text}");
    assert!(
        !format!("{:?}", imported.report).contains("PLANTED"),
        "{:#?}",
        imported.report
    );
    assert!(imported.document.is_dirty());
    examples_fit(&imported.document, imported.document.value());
}

fn examples_fit(document: &Document, value: &Value) {
    match value {
        Value::Object(fields) => {
            if let Some(schema) = fields.get("schema") {
                let named = fields.get("examples").and_then(Value::as_object);
                let named = named.into_iter().flatten().map(|(_, example)| &example["value"]);
                for example in fields.get("example").into_iter().chain(named) {
                    let found = validate(document.value(), schema, example, Dialect::OpenApi3_1);
                    assert!(found.is_empty(), "{found:?} for {example} in {schema}");
                }
            }
            fields.values().for_each(|field| examples_fit(document, field));
        }
        Value::Array(items) => items.iter().for_each(|item| examples_fit(document, item)),
        _ => {}
    }
}

pub fn at<'a>(imported: &'a Imported, pointer: &str) -> &'a Value {
    let found = imported.document.value().pointer(pointer);
    found.unwrap_or_else(|| panic!("nothing at {pointer} in\n{}", imported.document.text()))
}

pub fn notes(imported: &Imported) -> Vec<String> {
    let notes = imported.report.notes.iter();
    notes
        .map(|note| format!("{:?} | {} | {}", note.kind, note.place, note.detail))
        .collect()
}
