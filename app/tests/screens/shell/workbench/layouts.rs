use serde_json::json;

use super::super::arrangement::Side;
use super::PanelKind::*;
use super::*;
use crate::support::{book_visit, get_cat};

fn restore(view: View, layout: Arrangement) -> Option<Arrangement> {
    read_layout(view, write_layout(None, layout).unwrap()).map(|restored| restored.layout)
}

#[test]
fn every_default_layout_can_be_saved_and_restored() {
    for view in View::ALL {
        assert_eq!(restore(view, default_layout(view)), Some(default_layout(view)));
    }
}

#[test]
fn a_saved_layout_remembers_its_spec_and_requests() {
    let requests = [get_cat(), book_visit()].map(Slot::Request);
    let layout = default_layout(View::Send).with_requests(&requests, 0);
    let spec = Path::new("/specs/cafe.yaml");
    let restored = read_layout(View::Send, write_layout(Some(spec), layout.clone()).unwrap()).unwrap();
    assert_eq!(restored.spec.as_deref(), Some(spec));
    assert_eq!(restored.layout, layout);
}

#[test]
fn layouts_that_do_not_fit_are_refused() {
    let send = default_layout(View::Send);
    assert_eq!(restore(View::Schemas, send.clone()), None);
    assert_eq!(restore(View::Send, send.clone().without(Requests).unwrap()), None);
    assert_eq!(restore(View::Send, send.clone().with_edge(Side::Left, Docs)), None);
    assert_eq!(
        restore(
            View::Servers,
            default_layout(View::Servers).with_edge(Side::Left, Schema)
        ),
        None
    );
    let broken_tabs = Arrangement::Tabs {
        slots: vec![Slot::Panel(Requests)],
        active: 1,
    };
    assert_eq!(restore(View::Send, broken_tabs), None);
    let squashed = Arrangement::row([(0., Arrangement::tabs([Requests])), (5., Arrangement::tabs([Docs]))]);
    assert_eq!(restore(View::Send, squashed), None);
    let empty = Arrangement::row([(5., Arrangement::tabs([Requests])), (5., Arrangement::tabs([]))]);
    assert_eq!(restore(View::Send, empty), None);
}

#[test]
fn hidden_and_added_optional_panels_are_accepted() {
    let hidden = default_layout(View::Send).without(History).unwrap();
    assert_eq!(restore(View::Send, hidden.clone()), Some(hidden));
    let added = default_layout(View::Schemas).with_edge(Side::Bottom, Problems);
    assert_eq!(restore(View::Schemas, added.clone()), Some(added));
}

#[test]
fn the_second_panel_of_a_view_may_be_hidden_but_belongs_to_that_view_only() {
    let schemas = default_layout(View::Schemas);
    let without_example = schemas.clone().without(Example).unwrap();
    assert_eq!(restore(View::Schemas, without_example.clone()), Some(without_example));
    assert_eq!(restore(View::Schemas, schemas.without(Schema).unwrap()), None);
    assert_eq!(
        restore(View::Send, default_layout(View::Send).with_edge(Side::Right, Example)),
        None
    );
}

#[test]
fn other_versions_and_unknown_panels_are_refused() {
    let mut saved = write_layout(None, default_layout(View::Send)).unwrap();
    saved["version"] = json!(VERSION + 1);
    assert_eq!(read_layout(View::Send, saved), None);
    let text = write_layout(None, default_layout(View::Send)).unwrap().to_string();
    let unknown = serde_json::from_str(&text.replace("explorer", "toaster")).unwrap();
    assert_eq!(read_layout(View::Send, unknown), None);
    assert_eq!(read_layout(View::Send, json!(null)), None);
}

#[test]
fn a_shown_panel_goes_back_or_to_a_sensible_place() {
    let default = default_layout(View::Send);
    let hidden = default.clone().without(History).unwrap();
    assert_eq!(with_panel(&hidden, History, &default), default);

    let moved = hidden.with_edge(Side::Left, Schemas);
    let shown = with_panel(&moved, History, &default);
    let beside = shown
        .groups()
        .into_iter()
        .find(|(slots, _)| slots.contains(&Slot::Panel(Problems)));
    assert!(beside.unwrap().0.contains(&Slot::Panel(History)));

    let schemas = default_layout(View::Schemas);
    let shown = with_panel(&schemas, Problems, &schemas);
    assert!(shown.shows(&Slot::Panel(Problems)));
}
