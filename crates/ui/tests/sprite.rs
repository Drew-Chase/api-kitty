use super::Sprite;

const DRAWING: &str = r##"<svg xmlns="x" viewBox="0 0 8 6" fill="currentColor"><rect x="1" y="2" width="3" height="4" fill="#ff0000"/><rect x="0" y="0" width="1" height="1" fill="currentColor"/></svg>"##;

#[test]
fn rectangles_become_blocks() {
    let sprite = Sprite::parse(DRAWING).unwrap();
    assert_eq!(sprite.dimensions(), (8., 6.));
    assert_eq!(sprite.blocks.len(), 2);
    assert_eq!((sprite.blocks[0].width, sprite.blocks[0].height), (3., 4.));
    assert!(sprite.blocks[0].color.is_some());
    assert!(sprite.blocks[1].color.is_none());
}

#[test]
fn broken_drawings_are_refused() {
    assert_eq!(Sprite::parse("no drawing"), None);
    assert_eq!(Sprite::parse(r#"<svg viewBox="0 0 8 8"><rect x="1"/></svg>"#), None);
}
