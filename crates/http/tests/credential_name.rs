use super::is_credential_name;

#[test]
fn punctuation_and_case_do_not_matter() {
    for name in [
        "Authorization",
        "X-Api-Key",
        "x_api_key",
        "apiKey",
        "access_token",
        "userPassword",
        "Set-Cookie",
        "X.Access.Key",
    ] {
        assert!(is_credential_name(name), "{name}");
    }
    for name in ["author", "catId", "key", "Accept"] {
        assert!(!is_credential_name(name), "{name}");
    }
}
