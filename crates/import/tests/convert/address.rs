use std::collections::HashSet;

use super::*;
use crate::collection::Collection;

fn split_with(raw: &str, variables: &[Variable]) -> Target {
    let none = HashSet::new();
    let secrets = Secrets::gather(&Collection::default());
    split(raw, &Scope::new(&none).with(variables), &[], &secrets)
}

fn parts(raw: &str, variables: &[Variable]) -> (Vec<String>, String, String) {
    let target = split_with(raw, variables);
    let urls = target.servers.into_iter().map(|server| server.url).collect();
    (urls, target.path, target.query)
}

fn expected(url: &str, path: &str, query: &str) -> (Vec<String>, String, String) {
    (vec![url.to_owned()], path.to_owned(), query.to_owned())
}

#[test]
fn addresses_are_split_from_paths() {
    let host = [Variable::new("host", "a.example/v1/"), Variable::new("port", "81")];
    assert_eq!(
        parts("https://a.example/x/y?z=1#f", &[]),
        expected("https://a.example", "/x/y", "z=1")
    );
    assert_eq!(parts("{{host}}/x", &host), expected("http://a.example/v1", "/x", ""));
    assert_eq!(
        parts("https://{{host}}", &host),
        expected("https://a.example/v1", "", "")
    );
    assert_eq!(
        parts("localhost:{{port}}/x", &host),
        expected("http://localhost:81", "/x", "")
    );
    assert_eq!(
        parts("https://a:b@c.example/x", &[]),
        expected("https://c.example", "/x", "")
    );
    assert_eq!(parts("/x", &[]), (Vec::new(), "/x".to_owned(), String::new()));
    assert_eq!(parts("", &[]), (Vec::new(), String::new(), String::new()));
}

#[test]
fn a_variable_holding_the_whole_address_is_opened() {
    let url = [Variable::new("url", "https://a.example/cats?x=1")];
    assert_eq!(parts("{{url}}", &url), expected("https://a.example", "/cats", "x=1"));
}

#[test]
fn an_address_without_a_value_becomes_a_server_variable() {
    let target = split_with("{{base url}}/x", &[]);
    assert_eq!(target.servers[0].url, "{base_url}");
    assert_eq!(
        target.servers[0].variables,
        [("base_url".to_owned(), "http://localhost".to_owned())]
    );
    let target = split_with("https://{{tenant}}.example/x", &[]);
    assert_eq!(target.servers[0].url, "https://{tenant}.example");
    assert_eq!(
        target.servers[0].variables,
        [("tenant".to_owned(), "localhost".to_owned())]
    );
}
