use super::*;

#[test]
fn values_are_read_as_numbers_only_when_nothing_is_lost() {
    for (text, kind) in [
        ("5", "integer"),
        ("-5", "integer"),
        ("0", "integer"),
        ("true", "boolean"),
        ("04401", "string"),
        ("1.5", "string"),
        ("12345678901234567890", "string"),
        ("", "string"),
        ("-", "string"),
    ] {
        assert_eq!(kind_of(text), kind, "{text}");
    }
}

#[test]
fn a_parameter_seen_as_two_kinds_is_text() {
    let parameter = |example: &str| Parameter {
        name: "id".to_owned(),
        place: "query",
        description: None,
        required: true,
        example: Some(example.to_owned()),
        kinds: vec![kind_of(example)],
        is_secret: false,
    };
    let mut endpoint = Endpoint {
        parameters: vec![parameter("5")],
        ..Endpoint::default()
    };
    endpoint.absorb(Endpoint {
        parameters: vec![parameter("abc")],
        ..Endpoint::default()
    });
    assert_eq!(endpoint.parameters[0].to_value()["schema"]["type"], "string");
    assert_eq!(endpoint.parameters[0].to_value()["example"], "5");
    endpoint.absorb(Endpoint::default());
    assert!(!endpoint.parameters[0].required);
}
