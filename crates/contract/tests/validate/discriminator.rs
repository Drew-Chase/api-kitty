use serde_json::{Value, json};

use crate::validate::tests::messages;

fn pets() -> Value {
    json!({"components": {"schemas": {
        "Pet": {"required": ["kind"], "discriminator": {"propertyName": "kind", "mapping": {"feline": "#/components/schemas/Cat"}}},
        "Cat": {"allOf": [{"$ref": "#/components/schemas/Pet"}, {"required": ["lives"]}]},
        "Dog": {"required": ["bark"]}
    }}})
}

fn union() -> Value {
    json!({
        "oneOf": [{"$ref": "#/components/schemas/Cat"}, {"$ref": "#/components/schemas/Dog"}],
        "discriminator": {"propertyName": "kind", "mapping": {"feline": "Cat"}}
    })
}

#[test]
fn reports_against_the_chosen_alternative() {
    assert_eq!(
        messages(&pets(), &union(), &json!({"kind": "feline"})),
        ["lives|is missing, but the spec requires it"]
    );
    assert!(messages(&pets(), &union(), &json!({"kind": "Dog", "bark": 1})).is_empty());
}

#[test]
fn unknown_values_fall_back_to_the_alternatives() {
    assert_eq!(
        messages(&pets(), &union(), &json!({"kind": "Fish"})),
        ["|does not match any of: Cat, Dog"]
    );
}

#[test]
fn a_parent_applies_the_mapped_child_once() {
    let root = pets();
    let parent = &root["components"]["schemas"]["Pet"];
    let child = &root["components"]["schemas"]["Cat"];
    let instance = json!({"kind": "feline"});
    let expected = ["lives|is missing, but the spec requires it"];
    assert_eq!(messages(&root, parent, &instance), expected);
    assert_eq!(messages(&root, child, &instance), expected);
}
