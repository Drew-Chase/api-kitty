use super::*;

#[test]
fn shortcuts_are_written_with_capitals_and_plus_signs() {
    assert_eq!(shortcut_text("ctrl-shift-n"), "Ctrl+Shift+N");
    assert_eq!(shortcut_text("shift-escape"), "Shift+Escape");
    assert_eq!(shortcut_text("ctrl-,"), "Ctrl+,");
}

#[test]
fn every_command_becomes_an_item_that_points_back_to_it() {
    let commands = crate::commands::all();
    let items = command_items(&commands);
    assert_eq!(items.len(), commands.len());
    assert!(items.iter().all(|item| item.group == Group::Commands));
    assert_eq!(items[0].target, Target::Command(0));
    assert_eq!(items[0].detail, "Ctrl+O");
}

#[test]
fn uses_are_counted_in_words() {
    assert_eq!(uses_text(0), "Not used");
    assert_eq!(uses_text(1), "1 use");
    assert_eq!(uses_text(3), "3 uses");
}

#[test]
fn endpoints_are_searchable_by_method_path_and_summary() {
    let document = kitten_spec::Document::parse(ENDPOINTS, kitten_spec::Format::Yaml).expect("a valid spec");
    let outline = crate::state::Snapshot::new(document, 0).outline;
    let items = endpoint_items(&outline);
    assert_eq!(items.len(), 2);
    let post = items
        .iter()
        .find(|item| item.method == Some(Method::Post))
        .expect("a POST item");
    assert_eq!(post.label, "/visits");
    assert!(post.search.contains("POST"));
    assert!(post.search.contains("Book a visit"));
    assert!(
        items
            .iter()
            .any(|item| item.target == Target::Endpoint(OperationKey::new(Method::Get, "/visits")))
    );
}

const ENDPOINTS: &str = "openapi: 3.0.3
info:
  title: Cafe
  version: 1.0.0
paths:
  /visits:
    post:
      summary: Book a visit
      responses:
        '201':
          description: Created
    get:
      responses:
        '200':
          description: OK
";
