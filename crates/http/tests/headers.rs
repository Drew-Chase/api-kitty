use super::*;
use crate::Secret;

fn request_with(headers: &[(&str, &str)]) -> HttpRequest {
    let mut request = HttpRequest::new("GET", "http://example.test");
    request.headers = headers
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    request
}

#[test]
fn user_headers_override_and_may_repeat() {
    let mut request = request_with(&[("accept", "a"), ("Accept", "b"), ("Authorization", "mine")]);
    request.auth = vec![Auth::Bearer(Secret::from("token"))];

    let headers = request_headers(&request, None).unwrap();

    let accepted: Vec<_> = headers.get_all(ACCEPT).iter().collect();
    assert_eq!(accepted, ["a", "b"]);
    assert_eq!(headers[AUTHORIZATION], "mine");
}

#[test]
fn cookie_auth_joins_a_user_cookie() {
    let mut request = request_with(&[("Cookie", "a=1")]);
    request.auth = vec![Auth::Cookie {
        name: "b".into(),
        value: Secret::from("2"),
    }];

    let headers = request_headers(&request, None).unwrap();

    assert_eq!(headers[COOKIE], "a=1; b=2");
}

#[test]
fn a_bad_header_is_named_without_its_value() {
    let name_error = request_headers(&request_with(&[("X Y: s3cret", "v")]), None);
    let value_error = request_headers(&request_with(&[("X-Ok", "s3cret\r\n")]), None);

    assert_eq!(name_error.unwrap_err(), HttpError::InvalidHeaderName("X Y".into()));
    assert_eq!(value_error.unwrap_err(), HttpError::InvalidHeaderValue("X-Ok".into()));
}
