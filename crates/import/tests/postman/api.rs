use serde_json::json;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{header, method, path, query_param},
};

use super::*;
use crate::support::{fixture, import};

fn client(server: &MockServer) -> Client {
    let http = Arc::new(HttpClient::new().unwrap());
    Client::new(http, Region::Europe, Secret::new("PLANTED-key")).at(server.uri())
}

fn page(from: usize, count: usize) -> Value {
    let collections =
        (from..from + count).map(|number| json!({ "uid": format!("1-{number}"), "name": format!("C{number}") }));
    json!({ "collections": collections.collect::<Vec<Value>>() })
}

async fn answer(server: &MockServer, template: ResponseTemplate) {
    Mock::given(method("GET")).respond_with(template).mount(server).await;
}

#[tokio::test]
async fn every_page_is_listed_with_the_key() {
    let server = MockServer::start().await;
    for (offset, count) in [(0, 100), (100, 20)] {
        Mock::given(path("/collections"))
            .and(header("x-api-key", "PLANTED-key"))
            .and(query_param("limit", "100"))
            .and(query_param("offset", offset.to_string()))
            .respond_with(ResponseTemplate::new(200).set_body_json(page(offset, count)))
            .expect(1)
            .mount(&server)
            .await;
    }
    assert_eq!(client(&server).list().await.unwrap().collections.len(), 120);
}

#[tokio::test]
async fn a_server_that_repeats_itself_does_not_loop() {
    let server = MockServer::start().await;
    answer(&server, ResponseTemplate::new(200).set_body_json(page(0, 100))).await;
    assert_eq!(client(&server).list().await.unwrap().collections.len(), 100);
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn a_collection_is_downloaded() {
    let server = MockServer::start().await;
    let file: Value = serde_json::from_str(&std::fs::read_to_string(fixture("postman.json")).unwrap()).unwrap();
    Mock::given(path("/collections/1-abc"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "collection": file })))
        .mount(&server)
        .await;
    let loaded = client(&server).fetch("1-abc").await.unwrap();
    assert_eq!(import(&loaded).name, "Treats");
    assert!(matches!(
        client(&server).fetch("../me").await,
        Err(ImportError::PostmanAnswer)
    ));
}

#[tokio::test]
async fn refusals_are_explained_without_the_key() {
    for (status, expected) in [(401, "didn't accept"), (429, "limiting"), (302, "302"), (500, "500")] {
        let server = MockServer::start().await;
        answer(&server, ResponseTemplate::new(status)).await;
        let message = client(&server).list().await.unwrap_err().to_string();
        assert!(message.contains(expected) && !message.contains("PLANTED"), "{message}");
    }
}

#[tokio::test]
async fn an_answer_that_is_not_a_list_is_refused() {
    for body in ["", "[]", "{\"collections\": 1}"] {
        let server = MockServer::start().await;
        answer(&server, ResponseTemplate::new(200).set_body_string(body)).await;
        assert!(
            matches!(client(&server).list().await, Err(ImportError::PostmanAnswer)),
            "{body}"
        );
    }
}
