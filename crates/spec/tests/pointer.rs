use super::Pointer;

#[test]
fn text_round_trips() {
    for text in ["", "/", "/a", "/paths/~1cats~1{id}/get", "/a~0b/0"] {
        assert_eq!(Pointer::parse(text).unwrap().to_string(), text);
    }
}

#[test]
fn escapes_are_read_and_written() {
    let pointer = Pointer::root().child("paths").child("/a~b").child(3);
    assert_eq!(pointer.to_string(), "/paths/~1a~0b/3");
    assert_eq!(Pointer::parse("/paths/~1a~0b/3").unwrap(), pointer);
    assert_eq!(pointer.segments(), ["paths", "/a~b", "3"]);
}

#[test]
fn broken_pointers_are_refused() {
    for text in ["a", "#/a", "/a~", "/a~2"] {
        assert!(Pointer::parse(text).is_err(), "{text}");
    }
}

#[test]
fn parents_end_at_the_root() {
    let pointer = Pointer::parse("/a/b").unwrap();
    assert_eq!(pointer.parent().unwrap().to_string(), "/a");
    assert_eq!(Pointer::root().parent(), None);
}

#[test]
fn fragments_are_percent_encoded() {
    let pointer = Pointer::parse("/paths/~1cats~1{id}/get").unwrap();
    assert_eq!(pointer.to_fragment(), "#/paths/~1cats~1%7Bid%7D/get");
    assert_eq!(Pointer::from_fragment(&pointer.to_fragment()), Some(pointer.clone()));
    assert_eq!(Pointer::from_fragment("#/paths/~1cats~1{id}/get"), Some(pointer));
    assert_eq!(Pointer::from_fragment("other.yaml#/a"), None);
    assert_eq!(Pointer::from_fragment("#/a%f"), None);
}
