use wiremock::matchers::{any, body_string, body_string_contains, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

use crate::support::{Ending, get, raw_server, reply, send};
use crate::{Auth, HttpClient, HttpError, HttpRequest, Part, PartValue, RequestBody, Secret};

async fn redirecting(status: u16, location: &str) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(path("/start"))
        .respond_with(ResponseTemplate::new(status).insert_header("Location", location))
        .mount(&server)
        .await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    server
}

fn authorised(url: String) -> HttpRequest {
    let mut request = get(url);
    request.auth = vec![
        Auth::Bearer(Secret::from("token")),
        Auth::Header {
            name: "X-Custom".into(),
            value: Secret::from("custom"),
        },
        Auth::Cookie {
            name: "id".into(),
            value: Secret::from("7"),
        },
    ];
    request.headers = vec![("X-Api-Key".into(), "key".into()), ("X-Trace".into(), "kept".into())];
    request
}

async fn last_request(server: &MockServer) -> Request {
    server.received_requests().await.unwrap().pop().unwrap()
}

async fn run(request: HttpRequest) -> Result<crate::HttpResponse, HttpError> {
    HttpClient::new().unwrap().send(request).await
}

#[tokio::test]
async fn credentials_survive_a_redirect_on_the_same_server() {
    let server = redirecting(302, "/next").await;

    let response = run(authorised(format!("{}/start", server.uri()))).await.unwrap();

    let received = last_request(&server).await;
    assert_eq!(response.final_url, format!("{}/next", server.uri()));
    for name in ["authorization", "x-custom", "cookie", "x-api-key", "x-trace"] {
        assert!(received.headers.contains_key(name), "{name}");
    }
}

#[tokio::test]
async fn credentials_are_never_sent_to_another_host() {
    let other = redirecting(302, "/unused").await;
    let location = format!("{}/landing?echo=s3cret&page=2", other.uri());
    let server = redirecting(307, &location).await;
    let mut request = authorised(format!("{}/start", server.uri()));
    request.auth.push(Auth::Query {
        name: "key".into(),
        value: Secret::from("s3cret"),
    });

    run(request).await.unwrap();

    let received = last_request(&other).await;
    for name in ["authorization", "x-custom", "cookie", "x-api-key"] {
        assert!(!received.headers.contains_key(name), "{name}");
    }
    assert!(received.headers.contains_key("x-trace"));
    assert_eq!(received.url.query(), Some("page=2"));
}

#[tokio::test]
async fn redirects_can_be_turned_off() {
    let server = redirecting(302, "/next").await;
    let mut request = get(format!("{}/start", server.uri()));
    request.options.follow_redirects = false;

    assert_eq!(run(request).await.unwrap().status, 302);
}

#[tokio::test]
async fn see_other_switches_to_get_without_a_body() {
    let server = redirecting(303, "/next").await;
    let mut request = HttpRequest::new("post", format!("{}/start", server.uri()));
    request.body = RequestBody::Text {
        content_type: "text/plain".into(),
        text: "payload".into(),
    };

    run(request).await.unwrap();

    let received = last_request(&server).await;
    assert_eq!(received.method.as_str(), "GET");
    assert!(received.body.is_empty());
    assert!(!received.headers.contains_key("content-type"));
}

#[tokio::test]
async fn a_temporary_redirect_resends_the_body() {
    let server = redirecting(307, "/next").await;
    let mut request = HttpRequest::new("POST", format!("{}/start", server.uri()));
    request.body = RequestBody::Form(vec![("a".into(), "b c".into())]);

    run(request).await.unwrap();

    let received = last_request(&server).await;
    assert_eq!(received.method.as_str(), "POST");
    assert_eq!(received.body, b"a=b+c");
}

#[tokio::test]
async fn endless_redirects_stop() {
    let server = redirecting(302, "/start").await;

    let error = run(get(format!("{}/start", server.uri()))).await.unwrap_err();

    assert!(error.to_string().contains("redirected more than 10 times"));
}

#[tokio::test]
async fn multipart_bodies_carry_text_and_files() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("notes.txt");
    std::fs::write(&file, "from disk").unwrap();
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(body_string_contains("plain value"))
        .and(body_string_contains("filename=\"notes.txt\""))
        .and(body_string_contains("from disk"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let mut request = HttpRequest::new("POST", server.uri());
    request.headers = vec![("Content-Type".into(), "multipart/form-data".into())];
    request.body = RequestBody::Multipart(vec![
        Part {
            name: "field".into(),
            value: PartValue::Text("plain value".into()),
        },
        Part {
            name: "upload".into(),
            value: PartValue::File(file),
        },
    ]);

    assert_eq!(run(request).await.unwrap().status, 204);
    let content_type = last_request(&server).await.headers["content-type"].clone();
    assert!(content_type.to_str().unwrap().contains("boundary="));
}

#[tokio::test]
async fn a_file_body_is_sent_with_its_length() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("data.bin");
    std::fs::write(&file, "contents").unwrap();
    let server = MockServer::start().await;
    Mock::given(body_string("contents"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let mut request = HttpRequest::new("PUT", server.uri());
    request.body = RequestBody::File {
        content_type: String::new(),
        path: file,
    };

    assert_eq!(run(request).await.unwrap().status, 204);
    let headers = last_request(&server).await.headers;
    assert_eq!(headers["content-length"], "8");
    assert_eq!(headers["content-type"], "application/octet-stream");
}

#[test]
fn a_missing_file_is_named() {
    let mut request = HttpRequest::new("POST", "http://127.0.0.1:9");
    request.body = RequestBody::File {
        content_type: "text/plain".into(),
        path: "/no/such/file".into(),
    };

    let error = send(request).unwrap_err();

    assert!(error.to_string().contains("/no/such/file"), "{error}");
}

#[test]
fn repeated_and_non_utf8_headers_are_kept() {
    let server = raw_server(reply("X-Twice: one\r\nX-Twice: two\r\n", b""), Ending::Close);
    let binary = raw_server(
        b"HTTP/1.1 200 OK\r\nX-Latin: caf\xe9\r\nContent-Length: 0\r\n\r\n".to_vec(),
        Ending::Close,
    );

    let repeated = send(get(&server.url)).unwrap().headers;
    let latin = send(get(&binary.url)).unwrap().headers;

    let twice: Vec<&str> = repeated
        .iter()
        .filter(|(name, _)| name == "x-twice")
        .map(|(_, value)| value.as_str())
        .collect();
    assert_eq!(twice, ["one", "two"]);
    assert!(latin.contains(&("x-latin".into(), "caf\u{e9}".into())));
}

#[tokio::test]
async fn every_spelling_of_a_credential_header_stays_with_its_host() {
    let other = redirecting(302, "/unused").await;
    let server = redirecting(302, &format!("{}/landing", other.uri())).await;
    let names = [
        "api_key",
        "x_api_key",
        "x-access_key",
        "x-password",
        "x-passwd",
        "x-credential",
        "my-auth",
    ];
    let mut request = get(format!("{}/start", server.uri()));
    request.headers = names.map(|name| (name.to_owned(), "s3cret".to_owned())).to_vec();

    run(request).await.unwrap();

    let received = last_request(&other).await;
    for name in names {
        assert!(!received.headers.contains_key(name), "{name}");
    }
}

#[tokio::test]
async fn a_redirect_that_cannot_be_followed_is_the_response() {
    for location in ["myapp://callback?code=1", "http://", "mailto:cat@example.test"] {
        let server = redirecting(302, location).await;

        let response = run(get(format!("{}/start", server.uri()))).await.unwrap();

        assert_eq!(response.status, 302, "{location}");
        assert!(response.headers.contains(&("location".into(), location.into())));
        assert_eq!(response.final_url, format!("{}/start", server.uri()));
    }
}
