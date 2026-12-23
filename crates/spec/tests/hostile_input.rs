use std::time::{Duration, Instant};

use serde_json::json;

use crate::{
    Document, Format,
    random_edits::{COMPACT, Random, random_edit},
    whisker_cafe::{JSON, YAML, at},
};

const FRAGMENTS: [&str; 30] = [
    "\n", "  ", "\t", ":", ": ", "- ", "-", "? ", "[", "]", "{", "}", ",", "#", " #", "&a ", "*a", "!!str ", "!", "|",
    ">", "'", "\"", "\\", "\r", "\u{feff}", "é", "---\n", "...\n", "<<: ",
];

fn mutate(random: &mut Random, text: &str) -> String {
    let characters: Vec<char> = text.chars().collect();
    let length = characters.len().min(200);
    let start = random.below(characters.len() - length + 1);
    let mut mutated = characters[start..start + length].to_vec();
    for _ in 0..=random.below(6) {
        let position = random.below(mutated.len());
        let removed = random.below(3).min(mutated.len() - position);
        mutated.splice(position..position + removed, random.pick(&FRAGMENTS).chars());
    }
    mutated.into_iter().collect()
}

#[test]
fn broken_files_never_cause_a_panic() {
    let mut random = Random(42);
    let mut valid = 0;
    for (text, format) in [(YAML, Format::Yaml), (COMPACT, Format::Yaml), (JSON, Format::Json)] {
        for _ in 0..3_000 {
            let Ok(mut document) = Document::parse(mutate(&mut random, text), format) else {
                continue;
            };
            valid += usize::from(document.syntax_error().is_none());
            document.problems();
            document.operations();
            for _ in 0..3 {
                random_edit(&mut random, &mut document).ok();
            }
            document.pointer_at_line(3);
        }
    }
    assert!(valid > 100, "{valid}");
}

#[test]
fn deep_nesting_is_refused() {
    for text in [
        "[".repeat(100_000),
        "- ".repeat(100_000),
        "{a: ".repeat(100_000),
        "[".repeat(200) + &"]".repeat(200),
    ] {
        for format in [Format::Yaml, Format::Json] {
            let document = Document::parse(text.clone(), format).unwrap();
            assert!(document.syntax_error().is_some());
        }
    }
}

#[test]
fn alias_bombs_are_refused() {
    let mut text = "a0: &a0 [x, x, x, x, x, x, x, x, x]\n".to_owned();
    for level in 1..30 {
        let aliases = vec![format!("*a{}", level - 1); 9].join(", ");
        text += &format!("a{level}: &a{level} [{aliases}]\n");
    }
    let started = Instant::now();
    let document = Document::parse(text, Format::Yaml).unwrap();
    assert!(document.syntax_error().unwrap().message.contains("too much data"));
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn aliases_that_contain_themselves_are_refused() {
    let document = Document::parse("a: &a [*a]\n", Format::Yaml).unwrap();
    assert!(document.syntax_error().is_some());
}

#[test]
fn circular_references_end() {
    let text = "openapi: 3.0.0\npaths:\n  /a:\n    $ref: '#/paths/~1b'\n  /b:\n    $ref: '#/paths/~1a'\n";
    let document = Document::parse(text, Format::Yaml).unwrap();
    assert_eq!(document.resolve(&at("/paths/~1a")), None);
    assert!(document.operations().is_empty());
    let loops = document.problems();
    assert_eq!(
        loops
            .iter()
            .filter(|problem| problem.message.contains("leads back to itself"))
            .count(),
        2
    );
}

#[test]
fn a_large_spec_stays_quick() {
    let (head, schemas) = YAML.split_once("  schemas:\n").unwrap();
    let schema = schemas.split("    CatInput:").next().unwrap();
    let copies: String = (0..2_000)
        .map(|index| schema.replacen("    Cat:", &format!("    Cat{index}:"), 1))
        .collect();
    let text = format!("{head}  schemas:\n{copies}{schemas}");
    let mut document = Document::parse(text, Format::Yaml).unwrap();
    let started = Instant::now();
    document.set(&at("/info/title"), json!("Big cafe")).unwrap();
    assert_eq!(document.problems().len(), 2_000);
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[test]
fn many_broken_references_stay_quick() {
    let paths: String = (0..1_500)
        .map(|index| format!("  /a{index}: {{x: {{$ref: '#/components/schemas/Thing{index}'}}, y: {{$ref: '#/components/schemas/ErrorResponse'}}}}\n"))
        .collect();
    let schemas: String = (0..1_500)
        .map(|index| format!("    Object{index}: {{type: object}}\n"))
        .collect();
    let text = format!("openapi: 3.0.0\npaths:\n{paths}components:\n  schemas:\n    ErrorRespons: {{}}\n{schemas}");
    let document = Document::parse(text, Format::Yaml).unwrap();
    let started = Instant::now();
    let problems = document.problems();
    assert!(started.elapsed() < Duration::from_secs(3), "{:?}", started.elapsed());
    let suggested = problems.iter().filter(|problem| problem.fix.is_some());
    assert_eq!(suggested.count(), 1_500);
}
