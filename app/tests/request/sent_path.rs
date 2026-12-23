use kitten_spec::Method;

use super::find_sent_operation;
use crate::support::spec;

const PATHS: &str = "\
openapi: 3.0.3
paths:
  /cats/{id}: { get: {} }
  /cats/newest: { get: {}, post: {} }
";

fn find(method: &str, path: &str) -> Option<(String, Vec<(String, String)>)> {
    let operations = spec(PATHS).operations();
    let found = find_sent_operation(&operations, method, path)?;
    let values = found.values.into_iter().map(|value| (value.name, value.value));
    Some((found.operation.path.clone(), values.collect()))
}

#[test]
fn reads_values_back_from_a_sent_path() {
    let (path, values) = find("GET", "/cats/a%2Fb+c?limit=5&token=hidden").unwrap();
    assert_eq!(path, "/cats/{id}");
    let expected = [("id", "a/b+c"), ("limit", "5"), ("token", "")];
    assert_eq!(
        values,
        expected.map(|(name, value)| (name.to_owned(), value.to_owned()))
    );
}

#[test]
fn a_written_path_wins_over_a_template() {
    assert_eq!(
        find(&Method::Get.to_string(), "/cats/newest").unwrap().0,
        "/cats/newest"
    );
}

#[test]
fn unknown_requests_are_not_matched() {
    assert!(find("DELETE", "/cats/1").is_none());
    assert!(find("GET", "/dogs/1").is_none());
}

#[test]
fn text_around_a_placeholder_is_matched() {
    let operations = spec(
        "\
openapi: 3.0.3
paths:
  /files/{name}: { get: {} }
  /files/{name}.json: { get: {} }
  /v{major}.{minor}/@{user}: { get: {} }
",
    )
    .operations();
    let find = |path: &str| {
        let found = find_sent_operation(&operations, "GET", path)?;
        let values = found.values.into_iter().map(|value| value.value);
        Some((found.operation.path.clone(), values.collect::<Vec<_>>().join("|")))
    };
    let expect = |template: &str, values: &str| Some((template.to_owned(), values.to_owned()));
    assert_eq!(find("/files/a%20b.json"), expect("/files/{name}.json", "a b"));
    assert_eq!(find("/files/.json"), expect("/files/{name}", ".json"));
    assert_eq!(find("/files/hidden.json"), expect("/files/{name}.json", ""));
    assert_eq!(find("/v1.20/@robin"), expect("/v{major}.{minor}/@{user}", "1|20|robin"));
    assert_eq!(find("/v1/@robin"), None);
    assert_eq!(find("/v1.20/robin"), None);
}
