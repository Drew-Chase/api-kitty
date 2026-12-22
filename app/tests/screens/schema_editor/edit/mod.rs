use kitten_spec::{Document, Format, SpecError};

use super::{Edited, Refusal};

pub const CAFE: &str = "\
openapi: 3.0.3 # keep 3.0
info: {title: Cafe,   version: '1'}
paths:
  /cats:
    get:
      responses:
        '200':
          description: Cats
          content:
            application/json:
              schema: { $ref: '#/components/schemas/Cat' }
            text/plain:
              schema:
                $ref: \"#/components/schemas/Cat/properties/name\"

components:
  schemas:
    # The residents
    Cat:
      type: object
      x-owner: cafe   # odd spacing
      required: [name, mood]
      discriminator: { propertyName: name }
      properties:
        name: # shown on the door
          type: string
          minLength: 1
          x-label:  Name
        mood:
          type: string
          enum: [playful, sleepy]
          default: sleepy
        age: { type: integer, minimum: 0 }

    Only:
      required:
        - one
      properties:
        one: { type: string }
";

pub fn cafe() -> Document {
    parse(CAFE)
}

pub fn parse(text: &str) -> Document {
    Document::parse(text, Format::Yaml).unwrap()
}

pub fn newer(text: &str) -> Document {
    parse(&text.replace("openapi: 3.0.3", "openapi: 3.1.0"))
}

pub fn edit<T>(spec: &mut Document, change: impl FnOnce(&mut Document) -> Edited<T>) -> Result<T, Refusal> {
    spec.as_one_step::<_, SpecError>(change).unwrap()
}

pub fn assert_changed(spec: &mut Document, removed: &[&str], added: &[&str]) {
    let after = spec.text().to_owned();
    assert!(spec.syntax_error().is_none(), "{after}");
    assert!(spec.undo(), "nothing changed");
    let before = spec.text().to_owned();
    assert!(!spec.can_undo(), "one action has to be one undo step");
    spec.redo();
    let missing = |lines: &str, others: &str| -> Vec<String> {
        let mut others: Vec<&str> = others.split('\n').collect();
        let mut missing = Vec::new();
        for line in lines.split('\n') {
            match others.iter().position(|other| *other == line) {
                Some(index) => drop(others.remove(index)),
                None => missing.push(line.trim().to_owned()),
            }
        }
        missing
    };
    assert_eq!(missing(&before, &after), removed, "removed lines, now\n{after}");
    assert_eq!(missing(&after, &before), added, "added lines, now\n{after}");
}
