use std::collections::BTreeMap;

use super::ServerSelection;
use crate::request::Redactor;
use crate::support::{SPEC, spec};

const STAGING: &str = "https://{region}.whisker.example/v1";

fn selection(region: &str) -> ServerSelection {
    let values = BTreeMap::from([("region".to_owned(), region.to_owned())]);
    ServerSelection {
        url: Some(STAGING.to_owned()),
        variables: BTreeMap::from([(STAGING.to_owned(), values)]),
        ..ServerSelection::default()
    }
}

#[test]
fn starts_with_the_first_server() {
    let servers = spec(SPEC).servers();
    let active = ServerSelection::default().active(&servers).unwrap();
    assert_eq!(
        (active.label.as_str(), active.address.as_str()),
        ("Local", "http://localhost:1")
    );
    assert!(ServerSelection::default().active(&[]).is_none());
}

#[test]
fn fills_in_variables_the_spec_allows() {
    let servers = spec(SPEC).servers();
    assert_eq!(
        selection("us").active(&servers).unwrap().address,
        "https://us.whisker.example/v1"
    );
    assert_eq!(
        selection("moon").active(&servers).unwrap().address,
        "https://eu.whisker.example/v1"
    );
}

#[test]
fn a_custom_address_is_stored_without_the_keys_in_its_query() {
    let stored = |url: &str| {
        let selection = ServerSelection {
            custom_url: Some(url.to_owned()),
            ..ServerSelection::default()
        };
        selection.without_secrets(&Redactor::default()).custom_url.unwrap()
    };
    assert_eq!(
        stored("https://cafe.example/v1?region=eu&api_key=hunter2&access%5Ftoken=abc#top"),
        "https://cafe.example/v1?region=eu&api_key=&access%5Ftoken=#top"
    );
    for unchanged in [
        "https://cafe.example/v1",
        "https://cafe.example?region=eu",
        "{base}/v1?a&b=",
    ] {
        assert_eq!(stored(unchanged), unchanged);
    }
}

#[test]
fn a_custom_address_is_stored_without_its_password() {
    let selection = ServerSelection {
        custom_url: Some("http://robin:hunter2@localhost:9/api".to_owned()),
        uses_custom: true,
        ..ServerSelection::default()
    };
    let active = selection.active(&[]).unwrap();
    assert_eq!(active.address, "http://robin:hunter2@localhost:9/api");
    assert_eq!(active.secret_scope(), "http://localhost:9/api");
    let stored = selection.without_secrets(&Redactor::default());
    assert_eq!(stored.custom_url.as_deref(), Some("http://localhost:9/api"));
}
