use super::PanelKind::*;
use super::*;
use crate::support::{book_visit, get_cat};

fn requests() -> [Slot; 2] {
    [Slot::Request(get_cat()), Slot::Request(book_visit())]
}

fn send_like() -> Arrangement {
    Arrangement::row([
        (200., Arrangement::tabs([Explorer])),
        (
            800.,
            Arrangement::row([
                (600., Arrangement::tabs([Requests])),
                (200., Arrangement::tabs([Response, Docs])),
            ]),
        ),
    ])
}

#[test]
fn removing_a_group_joins_what_is_left() {
    let left = send_like().without(Explorer).unwrap();
    assert!(matches!(&left, Arrangement::Split { parts, .. } if parts.len() == 2));
    let left = left.without(Response).unwrap().without(Docs).unwrap();
    assert_eq!(left, Arrangement::tabs([Requests]));
    assert_eq!(left.without(Requests), None);
}

#[test]
fn removing_a_tab_keeps_the_shown_one() {
    let tabs = Arrangement::Tabs {
        slots: [Response, Docs, History].map(Slot::Panel).to_vec(),
        active: 2,
    };
    let left = tabs.clone().without(Response).unwrap();
    assert!(left.shows(&Slot::Panel(History)));
    let left = tabs.without(History).unwrap();
    assert!(left.shows(&Slot::Panel(Docs)));
}

#[test]
fn requests_fill_their_place_and_gather_again() {
    let filled = send_like().with_requests(&requests(), 1);
    assert!(filled.shows(&Slot::Request(book_visit())));
    assert!(!filled.contains(Requests));
    let together = filled.with_requests_together().unwrap();
    assert!(
        together.has_same_shape(&Arrangement::row([
            (1., Arrangement::tabs([Explorer])),
            (1., Arrangement::tabs([Requests])),
            (1., Arrangement::tabs([Response, Docs])),
        ])) || together.has_same_shape(&send_like())
    );
}

#[test]
fn requests_docked_apart_gather_in_the_first_place() {
    let [first, second] = requests().map(|slot| Arrangement::Tabs {
        slots: vec![slot],
        active: 0,
    });
    let apart = Arrangement::row([(1., first), (1., Arrangement::tabs([Response])), (1., second)]);
    assert_eq!(apart.only_request_group(), None);
    let together = apart.with_requests_together().unwrap();
    assert_eq!(
        together.slots().cloned().collect::<Vec<_>>(),
        [Requests, Response].map(Slot::Panel)
    );
}

#[test]
fn an_edge_panel_joins_a_split_in_the_same_direction() {
    let docked = send_like().with_edge(Side::Left, Schemas);
    let Arrangement::Split { parts, .. } = docked else {
        panic!("a split")
    };
    assert_eq!(parts[0].content, Arrangement::tabs([Schemas]));
    assert_eq!(parts.len(), 3);
}
