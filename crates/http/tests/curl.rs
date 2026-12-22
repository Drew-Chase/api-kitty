use super::*;
use crate::Secret;

#[test]
fn a_plain_get_is_short() {
    let command = to_curl(&HttpRequest::new("get", "http://example.test/a"));

    assert_eq!(
        command,
        "curl 'http://example.test/a' \\\n  --location \\\n  --compressed \\\n  --max-time 30"
    );
}

#[test]
fn single_quotes_survive_the_shell() {
    let mut request = HttpRequest::new("POST", "http://example.test");
    request.body = RequestBody::Text {
        content_type: "text/plain".into(),
        text: "it's $HOME `x`".into(),
    };

    let command = to_curl(&request);

    assert!(command.contains("--data-raw 'it'\\''s $HOME `x`'"), "{command}");
}

#[test]
fn secrets_become_placeholders() {
    let mut request = HttpRequest::new("GET", "http://u:url-s3cret@example.test");
    request.headers = vec![("Authorization".into(), "typed-s3cret".into())];
    request.auth = vec![
        Auth::Bearer(Secret::from("bearer-s3cret")),
        Auth::Query {
            name: "key".into(),
            value: Secret::from("query-s3cret"),
        },
        Auth::Cookie {
            name: "id".into(),
            value: Secret::from("cookie-s3cret"),
        },
    ];

    let command = to_curl(&request);

    assert!(!command.contains("s3cret"), "{command}");
    for placeholder in [
        "?key=<key>",
        "--user '<username>:<password>'",
        "Bearer <token>",
        "--cookie 'id=<id>'",
        "Authorization: <Authorization>",
    ] {
        assert!(command.contains(placeholder), "{placeholder}: {command}");
    }
}

#[test]
fn an_unfinished_url_still_hides_its_password() {
    let command = to_curl(&HttpRequest::new("GET", "http://u:s3cret@{host}:port"));

    assert!(!command.contains("s3cret"), "{command}");
    assert!(command.contains("--globoff"));
}

#[test]
fn files_are_referenced_not_inlined() {
    let mut request = HttpRequest::new("PUT", "http://example.test");
    request.body = RequestBody::Multipart(vec![
        Part {
            name: "a".into(),
            value: PartValue::Text("@not-a-file".into()),
        },
        Part {
            name: "b".into(),
            value: PartValue::File("/tmp/x;y".into()),
        },
    ]);

    let command = to_curl(&request);

    assert!(command.contains("--form-string 'a=@not-a-file'"));
    assert!(command.contains("--form 'b=@\"/tmp/x;y\"'"));
}
