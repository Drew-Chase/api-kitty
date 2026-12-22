use super::*;

#[test]
fn basic_credentials_are_encoded() {
    let auth = Auth::Basic {
        username: Secret::from("user"),
        password: Secret::from("pass"),
    };

    assert_eq!(authorization_value(&auth).as_deref(), Some("Basic dXNlcjpwYXNz"));
}

#[test]
fn a_cookie_cannot_smuggle_another() {
    let auth = [Auth::Cookie {
        name: "a".into(),
        value: Secret::from("1; b=2"),
    }];

    assert!(cookie_header(&auth).is_err());
}
