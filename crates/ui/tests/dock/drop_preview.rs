use gpui_kit::{base::Placement, px, size};

use super::landing_area;

#[test]
fn a_split_covers_half_of_the_group() {
    let group = size(px(400.), px(300.));
    let right = landing_area(Some(Placement::Right), group);
    assert_eq!(
        (right.left(), right.size.width, right.size.height),
        (px(200.), px(200.), px(300.))
    );
    let bottom = landing_area(Some(Placement::Bottom), group);
    assert_eq!(
        (bottom.top(), bottom.size.width, bottom.size.height),
        (px(150.), px(400.), px(150.))
    );
}

#[test]
fn a_new_tab_covers_the_whole_group() {
    let group = size(px(400.), px(300.));
    assert_eq!(landing_area(None, group).size, group);
}
