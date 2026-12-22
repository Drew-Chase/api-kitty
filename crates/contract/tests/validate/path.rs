use super::*;

#[test]
fn renders_keys_and_indexes() {
    let segments = [
        Segment::Index(0),
        Segment::Key("name".to_owned()),
        Segment::Key("x.y".to_owned()),
    ];
    assert_eq!(render(&segments), "[0].name[\"x.y\"]");
    assert_eq!(render(&[]), "");
}
