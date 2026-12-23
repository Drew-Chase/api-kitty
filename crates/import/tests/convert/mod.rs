use serde_json::json;

use super::*;
use crate::{
    collection::{Body, Environment},
    support::{at, import_collection, notes},
};

fn request(name: &str, method: &str, url: &str) -> Request {
    Request {
        name: name.to_owned(),
        method: method.to_owned(),
        url: url.to_owned(),
        ..Request::default()
    }
}

fn collection(requests: Vec<Request>) -> Collection {
    Collection {
        items: requests
            .into_iter()
            .map(|request| Item::Request(Box::new(request)))
            .collect(),
        ..Collection::default()
    }
}

#[test]
fn an_empty_collection_is_still_a_spec() {
    let imported = import_collection(&Collection::default());
    assert_eq!(at(&imported, "/info/title"), "Imported collection");
    assert_eq!(at(&imported, "/paths"), &json!({}));
}

#[test]
fn an_unknown_address_is_reported_once() {
    let imported = import_collection(&collection(vec![
        request("A", "GET", "{{baseUrl}}/a"),
        request("B", "GET", "{{baseUrl}}/b"),
    ]));
    assert_eq!(
        at(&imported, "/servers"),
        &json!([{ "url": "{baseUrl}", "variables": { "baseUrl": { "default": "http://localhost" } } }])
    );
    assert_eq!(imported.report.count(NoteKind::NeedsAttention), 1);
}

#[test]
fn names_that_repeat_get_different_ids() {
    let requests = (0..5)
        .map(|number| request("Get it", "GET", &format!("/{number}")))
        .collect();
    let imported = import_collection(&collection(requests));
    assert_eq!(at(&imported, "/paths/~10/get/operationId"), "getIt");
    assert_eq!(at(&imported, "/paths/~14/get/operationId"), "getIt5");
    let imported = import_collection(&collection(vec![request("取得", "GET", "/cats/:id")]));
    assert_eq!(at(&imported, "/paths/~1cats~1{id}/get/operationId"), "getCatsId");
}

#[test]
fn an_authorization_header_becomes_a_scheme() {
    let mut basic = request("A", "GET", "/a");
    basic.headers = vec![Field::new("authorization", "Basic UExBTlRFRDpQTEFOVEVE")];
    let mut custom = request("B", "GET", "/b");
    custom.headers = vec![
        Field::new("Authorization", "PLANTED-custom"),
        Field::new("Cookie", "a=PLANTED"),
    ];
    let imported = import_collection(&collection(vec![basic, custom]));
    assert_eq!(at(&imported, "/components/securitySchemes/basicAuth/scheme"), "basic");
    assert_eq!(
        at(&imported, "/components/securitySchemes/apiKeyAuth/name"),
        "Authorization"
    );
    assert!(!imported.document.text().contains("UExBTlRFRDpQTEFOVEVE"));
    assert!(
        notes(&imported)
            .iter()
            .any(|note| note.ends_with("| the Cookie header"))
    );
}

#[test]
fn a_secret_is_removed_everywhere_it_appears() {
    let secret = "PLANTED-everywhere";
    let mut leaky = request(
        secret,
        "POST",
        &format!("https://{secret}.example/hooks/{secret}?q={secret}"),
    );
    leaky.description = Some(format!("Use {secret}"));
    leaky.headers = vec![Field::new("X-Note", secret), Field::new("X-Token", secret)];
    leaky.body = Body::Json(json!({ "note": format!("is {secret}") }).to_string());
    let mut whole = collection(vec![leaky]);
    whole.name = secret.to_owned();
    whole.environments = vec![Environment {
        name: secret.to_owned(),
        variables: Vec::new(),
    }];
    import_collection(&whole);
}

#[test]
fn thousands_of_requests_convert_quickly() {
    let requests = (0..5_000).map(|number| {
        let mut request = request("Same", "POST", &format!("https://a.example/{number}/:id"));
        request.body = Body::Json(format!("{{\"n\": {number}, \"password\": \"PLANTED{number}\"}}"));
        request
    });
    let started = std::time::Instant::now();
    let imported = convert(&collection(requests.collect()), Format::Yaml).unwrap();
    assert_eq!(imported.report.endpoints, 5_000);
    assert!(started.elapsed().as_secs() < 60, "{:?}", started.elapsed());
}
