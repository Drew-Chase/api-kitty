use super::*;

fn fields(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect()
}

#[test]
fn each_app_names_its_settings_differently() {
    for pairs in [
        [
            ("grant_type", "client_credentials"),
            ("access_token_url", "u"),
            ("client_secret", "s"),
        ],
        [
            ("grantType", "client_credentials"),
            ("accessTokenUrl", "u"),
            ("clientSecret", "s"),
        ],
        [
            ("flow", "client_credentials"),
            ("accessTokenUrl", "u"),
            ("clientSecret", "s"),
        ],
    ] {
        let auth = read("oauth2", &fields(&pairs));
        let AuthKind::OAuth2(settings) = auth.kind else {
            panic!("not OAuth 2")
        };
        assert!(settings.flow == OAuth2Flow::ClientCredentials);
        assert_eq!(settings.token_url, "u");
        assert_eq!(auth.secrets, ["s"]);
    }
}

#[test]
fn keys_can_be_sent_in_three_places() {
    for (place, expected) in [
        ("header", KeyPlace::Header),
        ("queryparams", KeyPlace::Query),
        ("queryParams", KeyPlace::Query),
        ("cookie", KeyPlace::Cookie),
    ] {
        let auth = read(
            "apikey",
            &fields(&[("key", "X-Key"), ("value", "s"), ("placement", place)]),
        );
        assert!(
            auth.kind
                == AuthKind::ApiKey {
                    name: "X-Key".to_owned(),
                    place: expected
                }
        );
        assert_eq!(auth.secrets, ["s"]);
    }
}
