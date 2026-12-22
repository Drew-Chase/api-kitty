use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::executor::block_on;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::crypto::aws_lc_rs;
use tokio_rustls::rustls::pki_types::PrivateKeyDer;
use wiremock::matchers::{header, method};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::support::{Ending, PATIENCE, get, raw_server, refused_url, send};
use crate::{Auth, HttpClient, HttpError, Secret};

const PARTIAL_BODY: &str = "HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nstart";

#[test]
fn a_response_can_be_awaited_outside_tokio() {
    let server = raw_server("HTTP/1.1 201 Created\r\nContent-Length: 2\r\n\r\nok", Ending::Close);

    let response = send(get(&server.url)).unwrap();

    assert_eq!(response.status, 201);
    assert_eq!(response.reason, "Created");
    assert_eq!(&response.body[..], b"ok");
    assert!(!response.truncated);
    assert_eq!(response.final_url, format!("{}/", server.url));
}

#[tokio::test]
async fn the_default_user_agent_names_the_app() {
    let server = MockServer::start().await;
    Mock::given(header("user-agent", concat!("api-kitten/", env!("CARGO_PKG_VERSION"))))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let client = HttpClient::new().unwrap();

    let response = client.send(get(server.uri())).await.unwrap();

    assert_eq!(response.status, 204);
}

#[tokio::test]
async fn a_user_header_replaces_the_default() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(header("user-agent", "mine"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let mut request = get(server.uri());
    request.headers = vec![("User-Agent".into(), "mine".into())];
    let client = HttpClient::new().unwrap();

    assert_eq!(client.send(request).await.unwrap().status, 204);
}

#[test]
fn the_timeout_covers_a_silent_server() {
    let server = raw_server("", Ending::Hang);
    let mut request = get(&server.url);
    request.options.timeout = Duration::from_millis(100);

    let error = send(request).unwrap_err();

    assert_eq!(error, HttpError::TimedOut(Duration::from_millis(100)));
    server.disconnects.recv_timeout(PATIENCE).unwrap();
}

#[test]
fn the_timeout_covers_the_body_download() {
    let server = raw_server(PARTIAL_BODY, Ending::Hang);
    let mut request = get(&server.url);
    request.options.timeout = Duration::from_millis(100);

    assert!(matches!(send(request), Err(HttpError::TimedOut(_))));
}

#[test]
fn cancelling_during_the_body_closes_the_connection() {
    let server = raw_server(PARTIAL_BODY, Ending::Hang);
    let client = HttpClient::new().unwrap();
    let pending = client.send(get(&server.url));
    let handle = pending.cancel_handle();
    server.requests.recv_timeout(PATIENCE).unwrap();
    let started = Instant::now();

    handle.cancel();

    assert_eq!(block_on(pending).unwrap_err(), HttpError::Cancelled);
    server.disconnects.recv_timeout(PATIENCE).unwrap();
    assert!(started.elapsed() < PATIENCE);
}

#[test]
fn dropping_a_pending_request_closes_the_connection() {
    let server = raw_server(PARTIAL_BODY, Ending::Hang);
    let client = HttpClient::new().unwrap();
    let pending = client.send(get(&server.url));
    server.requests.recv_timeout(PATIENCE).unwrap();

    drop(pending);

    server.disconnects.recv_timeout(PATIENCE).unwrap();
}

#[tokio::test]
async fn the_client_can_be_dropped_inside_another_runtime() {
    let server = raw_server("", Ending::Hang);
    let client = HttpClient::new().unwrap();
    let pending = client.send(get(&server.url));

    drop(client);

    assert_eq!(pending.await.unwrap_err(), HttpError::Cancelled);
}

#[test]
fn a_refused_connection_says_what_to_check() {
    let error = send(get(refused_url())).unwrap_err();

    assert!(matches!(&error, HttpError::NoConnection(_)), "{error:?}");
    assert!(error.to_string().contains("Could not connect to 127.0.0.1:"));
}

#[test]
fn only_web_addresses_are_accepted() {
    for url in ["ftp://example.test", "file:///etc/hosts", "localhost:80", ""] {
        let error = send(get(url)).unwrap_err();

        assert!(matches!(error, HttpError::InvalidUrl(_)), "{url}");
    }
}

async fn self_signed_server() -> String {
    let certified = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_owned()]).unwrap();
    let key = PrivateKeyDer::try_from(certified.signing_key.serialize_der()).unwrap();
    let provider = Arc::new(aws_lc_rs::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![certified.cert.der().clone()], key)
        .unwrap();
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("https://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let Ok(mut secured) = acceptor.accept(stream).await else {
                continue;
            };
            let _ = secured.read(&mut [0; 2048]).await;
            let _ = secured
                .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
                .await;
            let _ = secured.shutdown().await;
        }
    });
    url
}

#[tokio::test]
async fn certificates_are_checked_unless_turned_off() {
    let url = self_signed_server().await;
    let client = HttpClient::new().unwrap();
    let mut trusting = get(&url);
    trusting.options.verify_tls = false;

    let rejected = client.send(get(&url)).await.unwrap_err();
    let accepted = client.send(trusting).await.unwrap();
    let still_rejected = client.send(get(&url)).await.unwrap_err();

    assert!(matches!(rejected, HttpError::Tls(_)), "{rejected:?}");
    assert_eq!(accepted.status, 204);
    assert!(matches!(still_rejected, HttpError::Tls(_)));
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn secrets_stay_out_of_logs_errors_and_debug_output() {
    let log = Log::default();
    let writer = log.clone();
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_writer(move || writer.clone())
        .init();
    let secrets = |url: String| {
        let mut request = get(url.replace("://", "://someone:pa55-in-url@"));
        request.auth = vec![
            Auth::Query {
                name: "key".into(),
                value: Secret::from("qu3ry-secret"),
            },
            Auth::Cookie {
                name: "id".into(),
                value: Secret::from("c00kie-secret"),
            },
            Auth::Header {
                name: "X-Custom".into(),
                value: Secret::from("h3ader-secret"),
            },
        ];
        request
    };
    let server = raw_server("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n", Ending::Close);

    let request = secrets(server.url.clone());
    let debugged_request = format!("{request:?}");
    let response = send(request).unwrap();
    let error = send(secrets(refused_url())).unwrap_err();
    let sent = server.requests.recv_timeout(PATIENCE).unwrap();
    let logged = String::from_utf8_lossy(&log.0.lock().unwrap()).into_owned();

    assert!(sent.contains("key=qu3ry-secret"));
    assert!(logged.contains("sending request"));
    assert!(response.final_url.ends_with("/?key=hidden"));
    let shown = format!("{logged}{debugged_request}{response:?}{error}{error:?}");
    for secret in ["pa55-in-url", "qu3ry-secret", "c00kie-secret", "h3ader-secret"] {
        assert!(!shown.contains(secret), "{secret} leaked");
    }
}
