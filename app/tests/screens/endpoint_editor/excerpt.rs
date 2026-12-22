use kitten_spec::{Document, Format, Method};

use super::Excerpt;
use crate::state::OperationKey;
use crate::support::{at, spec};

const SPEC: &str = "\
openapi: 3.0.3
paths:
  /cats:
    parameters:
      - { name: a, in: query }
    post:
      responses: {}

    get:
      summary: List
      description: |
        One

        Two
      responses: {}

  /dogs:
    get: { responses: {} }
";

fn cats() -> OperationKey {
    OperationKey::new(Method::Get, "/cats")
}

fn numbers(excerpt: &Excerpt) -> Vec<usize> {
    excerpt.lines.iter().map(|line| line.number).collect()
}

#[test]
fn lines_keep_their_numbers_in_the_file() {
    let excerpt = Excerpt::read(&spec(SPEC), &cats(), Format::Yaml).unwrap();
    assert_eq!(numbers(&excerpt), [3, 4, 5, 9, 10, 11, 12, 13, 14, 15]);
    assert_eq!(excerpt.line(0), "/cats:");
    assert_eq!(excerpt.line(3), "  get:");
    let source: Vec<_> = SPEC.lines().collect();
    for (index, line) in excerpt.lines.iter().enumerate() {
        assert_eq!(excerpt.line(index).trim(), source[line.number - 1].trim());
    }
}

#[test]
fn one_line_endpoints_work() {
    let dogs = OperationKey::new(Method::Get, "/dogs");
    let excerpt = Excerpt::read(&spec(SPEC), &dogs, Format::Yaml).unwrap();
    assert_eq!(numbers(&excerpt), [17, 18]);
    let one_line = "{\"openapi\":\"3.1.0\",\"paths\":{\"/dogs\":{\"get\":{\"summary\":\"Dogs\"}}}}";
    let minified = Document::parse(one_line, Format::Json).unwrap();
    assert_eq!(numbers(&Excerpt::read(&minified, &dogs, Format::Json).unwrap()), [1]);
}

#[test]
fn only_edited_lines_are_marked() {
    let mut spec = spec(SPEC);
    let before = Excerpt::read(&spec, &cats(), Format::Yaml).unwrap();
    assert!(before.changed_since(&before).is_empty());
    spec.set(&at("/paths/~1cats/get/summary"), "All".into()).unwrap();
    let after = Excerpt::read(&spec, &cats(), Format::Yaml).unwrap();
    assert_eq!(after.changed_since(&before), 4..5);
    spec.remove(&at("/paths/~1cats/get/summary")).unwrap();
    let removed = Excerpt::read(&spec, &cats(), Format::Yaml).unwrap();
    assert!(removed.changed_since(&after).is_empty());
}

#[test]
fn the_other_format_shows_the_same_endpoint() {
    let source = spec(SPEC);
    let json = Excerpt::read(&source, &cats(), Format::Json).unwrap();
    let value: serde_json::Value = serde_json::from_str(&json.text).unwrap();
    assert_eq!(value["/cats"]["get"]["summary"], "List");
    let json_file = Document::parse(source.value().to_string(), Format::Json).unwrap();
    let yaml = Excerpt::read(&json_file, &cats(), Format::Yaml).unwrap();
    assert!(yaml.text.starts_with("/cats:\n") && !yaml.text.contains("openapi"));
}
