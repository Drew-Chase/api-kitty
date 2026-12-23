use serde_json::json;

use crate::{
    Document, Format, Severity, SpecError,
    whisker_cafe::{YAML, at, yaml},
};

const HEAD: &str = "openapi: 3.0.3\ninfo: {title: A, version: '1'}\n";

fn messages(text: &str) -> Vec<String> {
    let document = Document::parse(text, Format::Yaml).unwrap();
    document.problems().into_iter().map(|problem| problem.message).collect()
}

fn fix_first(document: &mut Document) {
    let problem = document.problems().remove(0);
    document.apply_fix(&problem.fix.unwrap()).unwrap();
}

#[test]
fn a_misspelled_schema_can_be_fixed() {
    let broken = YAML.replacen("schemas/Problem'\n      security", "schemas/Problm'\n      security", 1);
    let mut document = Document::parse(broken.as_str(), Format::Yaml).unwrap();
    let problems = document.problems();
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].message, "Can't find schema Problm. Did you mean Problem?");
    assert_eq!(problems[0].severity, Severity::Error);
    let line = broken.lines().position(|line| line.contains("Problm")).unwrap() + 1;
    assert_eq!(problems[0].line, line);
    let fix = problems[0].fix.clone().unwrap();
    document.apply_fix(&fix).unwrap();
    assert_eq!(document.text(), YAML);
    assert!(matches!(document.apply_fix(&fix), Err(SpecError::FixOutOfDate)));
}

#[test]
fn a_missing_404_can_be_added() {
    let mut document = yaml();
    document
        .remove(&at("/paths/~1visits~1{visitId}/put/responses/404"))
        .unwrap();
    let problem = document.problems().remove(0);
    assert_eq!(
        problem.message,
        "moveVisit has no 404 response, but its path has a parameter."
    );
    assert_eq!(problem.severity, Severity::Warning);
    assert_eq!(problem.fix.as_ref().unwrap().label, "Add 404");
    fix_first(&mut document);
    assert_eq!(document.problems(), []);
}

#[test]
fn missing_basics_are_reported() {
    assert_eq!(
        messages(""),
        [
            "The spec needs an openapi version, such as 3.1.0.",
            "The spec needs an info section with a title and a version.",
        ]
    );
    assert_eq!(
        messages("openapi: 3.0.0\ninfo: {}\n"),
        [
            "The spec needs a paths section.",
            "The info section needs a title.",
            "The info section needs a version.",
        ]
    );
    assert_eq!(messages("- a\n").len(), 1);
    assert!(messages("openapi: 4.0.0\ninfo: {title: a, version: b}\n")[0].contains("Use 3.0 or 3.1"));
}

#[test]
fn operations_are_checked() {
    let text = format!(
        "{HEAD}paths:\n  /a:\n    get: {{operationId: x}}\n    post: {{operationId: x, responses: {{'200': {{}}}}}}\n  b: {{}}\n"
    );
    assert_eq!(
        messages(&text),
        [
            "x has no responses.",
            "The operation ID x is already used by GET /a.",
            "The 200 response of x needs a description.",
            "The path b has to start with /.",
        ]
    );
}

#[test]
fn parameters_are_checked_and_fixed() {
    let text = format!(
        "{HEAD}paths:\n  /a/{{id}}/{{other}}:\n    get:\n      parameters:\n        - in: path\n          name: id\n        - in: body\n          name: c\n        - in: query\n        - name: d\n        - {{name: gone, in: path, required: true}}\n      responses:\n        default: {{description: ok}}\n"
    );
    assert_eq!(
        messages(&text),
        [
            "GET /a/{id}/{other} doesn't describe the path parameter other.",
            "The parameter id is in the path, so it has to be required.",
            "The parameter c can't be in body. Use path, query, header or cookie.",
            "This parameter needs a name.",
            "The parameter d needs an in: path, query, header or cookie.",
            "The path /a/{id}/{other} has no {gone} for this parameter.",
        ]
    );
    let mut document = Document::parse(text, Format::Yaml).unwrap();
    fix_first(&mut document);
    let added = at("/paths/~1a~1{id}~1{other}/get/parameters/5/name");
    assert_eq!(document.get(&added), Some(&json!("other")));
    fix_first(&mut document);
    let required = at("/paths/~1a~1{id}~1{other}/get/parameters/0/required");
    assert_eq!(document.get(&required), Some(&json!(true)));
    assert_eq!(document.problems().len(), 4);
}

#[test]
fn a_path_parameter_fix_creates_the_list() {
    let text =
        format!("{HEAD}paths:\n  /a/{{id}}:\n    get:\n      responses:\n        default: {{description: ok}}\n");
    let mut document = Document::parse(text, Format::Yaml).unwrap();
    fix_first(&mut document);
    assert_eq!(document.problems(), []);
}

#[test]
fn references_and_security_are_checked() {
    let text = format!(
        "{HEAD}paths: {{}}\nsecurity:\n  - tokn: []\n  - unrelated: []\ncomponents:\n  securitySchemes:\n    token: {{type: http, scheme: basic}}\n  schemas:\n    Unused:\n      properties:\n        self:\n          $ref: '#/components/schemas/Unused'\n        away:\n          $ref: other.yaml#/Cat\n        odd:\n          $ref: '#/a/b'\n"
    );
    assert_eq!(
        messages(&text),
        [
            "Can't find security scheme tokn. Did you mean token?",
            "Can't find security scheme unrelated.",
            "Nothing uses the schema Unused.",
            "other.yaml#/Cat is in another file, which API Kitten doesn't open.",
            "Can't find #/a/b.",
        ]
    );
    let mut document = Document::parse(text, Format::Yaml).unwrap();
    fix_first(&mut document);
    assert!(document.text().contains("  - token: []\n"));
}

#[test]
fn a_swagger_file_pasted_into_the_source_view_is_explained() {
    let mut document = yaml();
    document.set_text("swagger: '2.0'\n");
    assert!(document.problems()[0].message.contains("Swagger 2"));
}

#[test]
fn a_path_parameter_from_another_file_is_not_called_missing() {
    let lists = [
        ("", "\n      parameters: [{$ref: 'common.yaml#/id'}]"),
        ("\n    parameters: [{$ref: 'common.yaml#/id'}]", ""),
    ];
    for (shared, own) in lists {
        let text = format!(
            "{HEAD}paths:\n  /a/{{id}}:{shared}\n    get:{own}\n      responses:\n        default: {{description: ok}}\n"
        );
        assert_eq!(
            messages(&text),
            ["common.yaml#/id is in another file, which API Kitten doesn't open."]
        );
    }
}
