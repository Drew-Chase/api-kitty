use gpui_kit::{Bounds, point, px, size};

use super::{WindowEdge, sizes_with_docked};

#[test]
fn only_the_outer_strip_counts_as_an_edge() {
    let stage = Bounds::new(point(px(50.), px(40.)), size(px(1000.), px(700.)));
    assert_eq!(WindowEdge::at(point(px(55.), px(300.)), stage), Some(WindowEdge::Left));
    assert_eq!(
        WindowEdge::at(point(px(1045.), px(300.)), stage),
        Some(WindowEdge::Right)
    );
    assert_eq!(
        WindowEdge::at(point(px(500.), px(735.)), stage),
        Some(WindowEdge::Bottom)
    );
    assert_eq!(WindowEdge::at(point(px(500.), px(300.)), stage), None);
    assert_eq!(WindowEdge::at(point(px(10.), px(300.)), stage), None);
}

#[test]
fn a_docked_panel_takes_a_quarter_and_the_others_keep_their_shares() {
    let sizes = sizes_with_docked(&[Some(px(10.)), Some(px(200.)), Some(px(600.))], 0, px(800.));
    assert_eq!(sizes, [px(200.), px(150.), px(450.)]);
}

#[test]
fn unknown_sizes_share_what_is_left() {
    let sizes = sizes_with_docked(&[None, None, Some(px(1.))], 2, px(800.));
    assert_eq!(sizes, [px(300.), px(300.), px(200.)]);
}
