use serde_json::{Map, Value, json};

use crate::{
    Document, Format, Pointer, SpecError,
    whisker_cafe::{JSON, YAML},
};

pub(crate) const COMPACT: &str = "items:\n- - a\n  - b: 1\n    c: 2\n-   d: [x, y] # why\n    # inner\n    e: |\n      text\n\n      more\n# after\nlast: >+\n  folded\n  text\n\nend: {a: 1, 'b': \"c\"}";

const TEXTS: [&str; 34] = [
    "plain",
    "two words",
    "",
    " leading",
    "trailing ",
    "a: b",
    "a #b",
    "#start",
    "- dash",
    "yes",
    "null",
    "~",
    "12",
    "1.50",
    "0x1f",
    "1e3",
    "2026-01-01",
    "it's",
    "say \"hi\"",
    "back\\slash",
    "[a, b]",
    "{a}",
    "a, b",
    "*star",
    "&and",
    "!bang",
    "one\ntwo",
    "one\ntwo\n",
    "one\n\n  two\n\n",
    "\nfirst blank",
    "tab\there",
    "café 🐈",
    "\u{85}\u{2028}\u{feff}",
    "ends with colon:",
];

pub(crate) struct Random(pub u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn below(&mut self, limit: usize) -> usize {
        ((self.next() >> 8) % limit as u64) as usize
    }

    pub fn pick<'a, T>(&mut self, choices: &'a [T]) -> &'a T {
        &choices[self.below(choices.len())]
    }
}

fn random_value(random: &mut Random, depth: usize) -> Value {
    match random.below(if depth == 0 { 7 } else { 10 }) {
        0 => Value::Null,
        1 => json!(random.below(2) == 0),
        2 => json!(random.next() as i64),
        3 => json!(f64::from_bits(random.next()).clamp(-1e300, 1e300)),
        4 | 5 => json!(random.pick(&TEXTS)),
        6 => random.pick(&[json!([]), json!({})]).clone(),
        7 => (0..random.below(4)).map(|_| random_value(random, depth - 1)).collect(),
        _ => Value::Object(random_entries(random, depth)),
    }
}

fn random_entries(random: &mut Random, depth: usize) -> Map<String, Value> {
    (0..random.below(4))
        .map(|_| (random_key(random), random_value(random, depth - 1)))
        .collect()
}

fn random_key(random: &mut Random) -> String {
    let text = *random.pick(&TEXTS);
    let names = ["200", "x-new", "type", "description", "/a/{b}", "<<", text];
    (*random.pick(&names)).to_owned()
}

fn random_pointer(random: &mut Random, root: &Value) -> Pointer {
    let mut at = Pointer::root();
    let mut value = root;
    while random.below(6) > 0 {
        let next = match value {
            Value::Object(entries) if !entries.is_empty() => entries
                .iter()
                .nth(random.below(entries.len()))
                .map(|(key, value)| (at.child(key), value)),
            Value::Array(items) if !items.is_empty() => {
                let index = random.below(items.len());
                Some((at.child(index), &items[index]))
            }
            _ => None,
        };
        let Some((next_at, next_value)) = next else { break };
        at = next_at;
        value = next_value;
    }
    at
}

pub(crate) fn random_edit(random: &mut Random, document: &mut Document) -> Result<Option<(Pointer, Value)>, SpecError> {
    let at = random_pointer(random, document.value());
    let is_root = at.segments().is_empty();
    match random.below(8) {
        _ if is_root && document.value().is_object() => {
            let target = at.child(random_key(random));
            document.set(&target, random_value(random, 3)).map(|()| None)
        }
        0 | 1 if !is_root => document.remove(&at).map(|()| None),
        2 => document.rename(&at, &random_key(random)).map(|()| None),
        3 | 4 => {
            let target = match document.get(&at) {
                Some(Value::Array(_)) => at.child("-"),
                _ => at.child(random_key(random)),
            };
            document.set(&target, random_value(random, 3)).map(|()| None)
        }
        _ => {
            let value = random_value(random, 3);
            document.set(&at, value.clone())?;
            Ok(Some((at, value)))
        }
    }
}

fn is_expected_refusal(error: &SpecError) -> bool {
    matches!(
        error,
        SpecError::NotAContainer(_) | SpecError::NotAKey(_) | SpecError::AlreadyExists(_)
    )
}

fn run(text: &str, format: Format, seed: u64, edits: usize) {
    let mut random = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let mut document = Document::parse(text, format).unwrap();
    let mut history = vec![document.text().to_owned()];
    for _ in 0..edits {
        let before = document.text().to_owned();
        match random_edit(&mut random, &mut document) {
            Ok(Some((at, value))) => assert_eq!(document.get(&at), Some(&value), "seed {seed} at {at}"),
            Ok(None) => {}
            Err(error) => {
                assert!(is_expected_refusal(&error), "seed {seed}: {error}\n{before}");
                assert_eq!(document.text(), before);
            }
        }
        let reparsed = Document::parse(document.text(), format).unwrap();
        assert_eq!(reparsed.value(), document.value(), "seed {seed}");
        if document.text() != before {
            history.push(document.text().to_owned());
        }
    }
    assert_undo_and_redo(&mut document, &history);
}

fn assert_undo_and_redo(document: &mut Document, history: &[String]) {
    for expected in history.iter().rev().skip(1) {
        assert!(document.undo());
        assert_eq!(document.text(), expected);
    }
    assert!(!document.undo());
    for expected in &history[1..] {
        assert!(document.redo());
        assert_eq!(document.text(), expected);
    }
    assert!(!document.redo());
}

#[test]
fn random_edits_do_what_was_asked_in_yaml() {
    (1..=60).for_each(|seed| run(YAML, Format::Yaml, seed, 12));
}

#[test]
fn random_edits_do_what_was_asked_in_json() {
    (1..=60).for_each(|seed| run(JSON, Format::Json, seed, 12));
    (1..=200).for_each(|seed| run(r#"{"a":1,"b":[1,{"c":null}],"d":{}}"#, Format::Json, seed, 12));
}

#[test]
fn random_edits_do_what_was_asked_in_unusual_yaml() {
    let windows = format!("{COMPACT}\n").replace('\n', "\r\n");
    (1..=400).for_each(|seed| run(COMPACT, Format::Yaml, seed, 12));
    (1..=200).for_each(|seed| run(&windows, Format::Yaml, seed, 12));
    (1..=200).for_each(|seed| run("", Format::Yaml, seed, 12));
}

pub(crate) fn random_set(random: &mut Random, root: &Value) -> Option<(Pointer, Value)> {
    let at = random_pointer(random, root);
    let mut changed = at.lookup(root)?.clone();
    match &mut changed {
        Value::Object(entries) => {
            entries.retain(|_, _| random.below(4) > 0);
            for _ in 0..random.below(5) {
                let index = random.below(entries.len() + 1);
                let key = format!("new{}", random.below(1_000));
                if !entries.contains_key(&key) {
                    entries.shift_insert(index, key, random_value(random, 2));
                }
            }
        }
        Value::Array(items) => {
            items.retain(|_| random.below(4) > 0);
            for _ in 0..random.below(5) {
                items.insert(random.below(items.len() + 1), random_value(random, 2));
            }
        }
        _ => return None,
    }
    Some((at, changed))
}
