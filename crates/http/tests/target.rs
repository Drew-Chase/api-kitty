use super::*;
use crate::Secret;

fn query_key() -> Vec<Auth> {
    vec![Auth::Query {
        name: "api key".into(),
        value: Secret::from("s3cret"),
    }]
}

#[test]
fn query_pairs_join_the_existing_query() {
    let query = [("q".to_owned(), "a b&c".to_owned())];

    let target = parse_target("http://example.test/x?y=1#part", &query).unwrap();

    assert_eq!(target.url.as_str(), "http://example.test/x?y=1&q=a+b%26c");
}

#[test]
fn credentials_move_out_of_the_url() {
    let target = parse_target("http://me:p%40ss@example.test", &[]).unwrap();

    assert_eq!(target.url.as_str(), "http://example.test/");
    let Some(Auth::Basic { password, .. }) = target.url_credentials else {
        panic!("expected basic credentials");
    };
    assert_eq!(password.expose(), "p@ss");
}

#[test]
fn a_shown_url_hides_query_secrets() {
    let mut url = Url::parse("http://example.test/?a=1").unwrap();
    append_query_auth(&mut url, &query_key());

    let shown = redacted_url(&url, &query_key());

    assert_eq!(shown, "http://example.test/?a=1&api+key=hidden");
}

#[test]
fn an_invalid_url_is_not_repeated_in_the_error() {
    let error = parse_web_url("s3cret-without-a-scheme").unwrap_err();

    assert!(!error.to_string().contains("s3cret"));
}
