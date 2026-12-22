use std::time::Duration;

use gpui_kit::TestAppContext;

use super::{SchemaUsages, find_usages};
use crate::screens::schema_editor::model::usage::Place;
use crate::state::OperationKey;
use crate::support::{SPEC, TestApp, snapshot, wait};
use kitten_spec::Method;

const CIRCULAR: &str = "\
openapi: 3.1.0
info: { title: Tree, version: '1' }
components:
  schemas:
    Node:
      type: object
      properties:
        next: { $ref: '#/components/schemas/Node' }
        owner: { $ref: '#/components/schemas/Owner' }
    Owner:
      type: object
      properties:
        node: { $ref: '#/components/schemas/Node' }
";

#[test]
fn a_schema_does_not_count_its_own_links() {
    let found = find_usages(&snapshot(CIRCULAR), "Node");
    let places: Vec<_> = found.iter().map(|usage| usage.place.clone()).collect();
    assert_eq!(places, [Place::Schema("Owner".to_owned())]);
}

#[gpui_kit::test]
fn every_schema_is_counted_and_the_selected_one_is_searched(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let usages = cx.update(|cx| SchemaUsages::shared(&app.state, cx));
    cx.run_until_parked();
    assert!(usages.read_with(cx, |usages, _| usages.of("Cat").is_none()));
    assert_eq!(usages.read_with(cx, |usages, _| usages.count("Cat")), Some(2));
    document.update(cx, |document, cx| document.select_schema(Some("Cat".to_owned()), cx));
    cx.run_until_parked();
    let places: Vec<_> = usages.read_with(cx, |usages, _| {
        let found = usages.of("Cat").unwrap();
        found.iter().map(|usage| usage.place.clone()).collect()
    });
    let operation = |method, path| Place::Operation(OperationKey::new(method, path));
    assert_eq!(
        places,
        [
            operation(Method::Get, "/cats/{catId}"),
            operation(Method::Post, "/visits")
        ]
    );
}

#[gpui_kit::test]
fn the_search_follows_edits_after_a_pause(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(CIRCULAR, cx);
    let usages = cx.update(|cx| SchemaUsages::shared(&app.state, cx));
    document.update(cx, |document, cx| document.select_schema(Some("Node".to_owned()), cx));
    cx.run_until_parked();
    let link = crate::support::at("/components/schemas/Owner/properties/node");
    document.update(cx, |document, cx| document.remove(link, cx));
    wait(Duration::from_millis(300), cx);
    assert!(usages.read_with(cx, |usages, _| usages.of("Node").unwrap().is_empty()));
    assert_eq!(usages.read_with(cx, |usages, _| usages.count("Node")), Some(0));
}
