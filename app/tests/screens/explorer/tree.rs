use kitten_spec::Method;

use super::{Folds, Item, Section, Spot, items, position_of, position_of_operation, spot_at};
use crate::state::{OperationKey, Outline, Snapshot};
use crate::support::snapshot;

const SPEC: &str = "\
openapi: 3.0.3
info: { title: Whiskers, version: '1' }
tags: [{ name: visits }, { name: cats }, { name: unused }]
paths:
  /cats:
    get:
      tags: [cats]
      operationId: listCats
      summary: Every resident
      responses: {}
    post:
      tags: [cats, visits, cats]
      responses: {}
  /ping:
    get:
      responses: {}
components:
  schemas:
    Cat: { type: object }
";

fn cats() -> Snapshot {
    snapshot(SPEC)
}

fn described(outline: &Outline, items: &[Item]) -> Vec<String> {
    items
        .iter()
        .map(|item| match item {
            Item::Header {
                section, count, open, ..
            } => format!("{} {count} {open}", section.title()),
            Item::Operation { index, .. } => {
                let operation = &outline.operations[*index];
                format!("  {} {}", operation.method, operation.path)
            }
            Item::Schema { index, .. } => format!("  {}", outline.schemas[*index].name),
            Item::Scheme { index, .. } => format!("  {}", outline.security_schemes[*index].name),
        })
        .collect()
}

fn shown(folds: &Folds, filter: &str) -> Vec<String> {
    let cats = cats();
    described(&cats.outline, &items(&cats.outline, folds, filter))
}

#[test]
fn operations_are_grouped_in_the_order_of_the_spec_tags() {
    let expected = [
        "visits 1 true",
        "  POST /cats",
        "cats 2 true",
        "  GET /cats",
        "  POST /cats",
        "Untagged 1 true",
        "  GET /ping",
        "Schemas 1 false",
    ];
    assert_eq!(shown(&Folds::default(), ""), expected);
}

#[test]
fn folding_hides_rows_and_opens_the_schemas() {
    let mut folds = Folds::default();
    folds.toggle(&Section::Tag("cats".to_owned()));
    folds.toggle(&Section::Schemas);
    let expected = [
        "visits 1 true",
        "  POST /cats",
        "cats 2 false",
        "Untagged 1 true",
        "  GET /ping",
        "Schemas 1 true",
        "  Cat",
    ];
    assert_eq!(shown(&folds, ""), expected);
}

#[test]
fn the_filter_looks_at_path_summary_id_and_method() {
    let found = ["cats 1 true", "  GET /cats"];
    assert_eq!(shown(&Folds::default(), "RESIDENT"), found);
    assert_eq!(shown(&Folds::default(), "listcats"), found);
    assert_eq!(shown(&Folds::default(), "get /cats"), found);
    assert!(shown(&Folds::default(), "dogs").is_empty());
}

#[test]
fn filtering_opens_folded_groups() {
    let mut folds = Folds::default();
    folds.toggle(&Section::Tag("cats".to_owned()));
    assert_eq!(shown(&folds, "listCats"), ["cats 1 true", "  GET /cats"]);
}

#[test]
fn a_spot_is_found_again_after_folding() {
    let cats = cats();
    let mut folds = Folds::default();
    let before = items(&cats.outline, &folds, "");
    let key = OperationKey::new(Method::Get, "/ping");
    let position = position_of_operation(&cats.outline, &before, &key).unwrap();
    let spot = spot_at(&cats.outline, &before, position).unwrap();
    assert_eq!(spot, Spot::Operation(Section::Untagged, key));

    folds.toggle(&Section::Tag("visits".to_owned()));
    let after = items(&cats.outline, &folds, "");
    assert_eq!(position_of(&cats.outline, &after, &spot), Some(position - 1));
}
