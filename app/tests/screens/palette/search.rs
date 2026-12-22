use super::*;
use crate::screens::palette::items::Target;
use crate::state::OperationKey;
use kitten_spec::Method;

fn item(group: Group, search: &str) -> Item {
    Item {
        group,
        target: Target::Schema(search.to_owned()),
        method: None,
        label: search.to_owned(),
        detail: String::new(),
        icon: None,
        search: search.to_owned(),
    }
}

fn endpoint(path: &str) -> Item {
    Item {
        group: Group::Endpoints,
        target: Target::Endpoint(OperationKey::new(Method::Get, path)),
        method: Some(Method::Get),
        label: path.to_owned(),
        detail: String::new(),
        icon: None,
        search: format!("GET {path}"),
    }
}

#[test]
fn groups_appear_in_the_order_of_the_design() {
    let items = vec![
        item(Group::Commands, "visit reset"),
        item(Group::Schemas, "Visit"),
        endpoint("/visits"),
    ];
    let groups: Vec<Group> = search("visit", &items).iter().map(|section| section.group).collect();
    assert_eq!(groups, [Group::Endpoints, Group::Schemas, Group::Commands]);
}

#[test]
fn groups_without_a_match_are_left_out() {
    let items = vec![item(Group::Schemas, "Visit"), endpoint("/cats")];
    let sections = search("visit", &items);
    assert_eq!(sections.len(), 1);
    assert_eq!(sections[0].group, Group::Schemas);
}

#[test]
fn the_best_match_comes_first_within_a_group() {
    let items = vec![endpoint("/treats/visits"), endpoint("/visits")];
    let sections = search("visits", &items);
    assert_eq!(sections[0].hits, [1, 0]);
}

#[test]
fn an_empty_query_keeps_the_original_order() {
    let items = vec![endpoint("/b"), endpoint("/a")];
    assert_eq!(search("", &items)[0].hits, [0, 1]);
}

#[test]
fn each_group_is_capped() {
    let items: Vec<Item> = (0..40).map(|index| endpoint(&format!("/item/{index}"))).collect();
    let shown = search("", &items)[0].hits.len();
    assert_eq!(shown, 30);
}

#[test]
fn unrelated_text_does_not_match() {
    let items = vec![item(Group::Schemas, "Visit")];
    assert!(search("uses", &items).is_empty());
}

#[test]
fn a_result_maps_to_its_row_after_the_group_headings() {
    let sections = vec![
        Section {
            group: Group::Endpoints,
            hits: vec![0, 1],
        },
        Section {
            group: Group::Schemas,
            hits: vec![2],
        },
    ];
    assert_eq!(child_index(&sections, 0), 1);
    assert_eq!(child_index(&sections, 1), 2);
    assert_eq!(child_index(&sections, 2), 4);
}
