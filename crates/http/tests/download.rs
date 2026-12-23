use async_compression::tokio::bufread::{BrotliEncoder, DeflateEncoder, GzipEncoder, ZlibEncoder};
use futures::executor::block_on;
use tokio::io::{AsyncRead, AsyncReadExt};

use crate::support::{Ending, get, raw_server, reply, send};
use crate::{HttpError, HttpResponse};

fn encoded(mut encoder: impl AsyncRead + Unpin) -> Vec<u8> {
    let mut output = Vec::new();
    block_on(encoder.read_to_end(&mut output)).unwrap();
    output
}

fn fetch(response: Vec<u8>, max_body_bytes: u64) -> Result<HttpResponse, HttpError> {
    let server = raw_server(response, Ending::Close);
    let mut request = get(&server.url);
    request.options.max_body_bytes = max_body_bytes;
    send(request)
}

#[test]
fn a_body_over_the_limit_is_cut() {
    let response = fetch(reply("", b"0123456789"), 4).unwrap();

    assert_eq!(&response.body[..], b"0123");
    assert!(response.truncated);
}

#[test]
fn a_body_at_the_limit_is_whole() {
    let response = fetch(reply("", b"0123"), 4).unwrap();

    assert_eq!(&response.body[..], b"0123");
    assert!(!response.truncated);
}

#[test]
fn compressed_bodies_are_decoded_and_headers_kept() {
    let text: &[u8] = b"hello hello hello";
    let bodies = [
        ("gzip", encoded(GzipEncoder::new(text))),
        ("br", encoded(BrotliEncoder::new(text))),
        ("deflate", encoded(ZlibEncoder::new(text))),
    ];
    for (name, body) in bodies {
        let response = fetch(reply(&format!("Content-Encoding: {name}\r\n"), &body), 1024).unwrap();

        assert_eq!(&response.body[..], text, "{name}");
        assert!(response.headers.contains(&("content-encoding".into(), name.into())));
    }
}

#[test]
fn a_compression_bomb_stops_at_the_decoded_limit() {
    let zeros = vec![0; 32 * 1024 * 1024];
    let body = encoded(GzipEncoder::new(zeros.as_slice()));

    let response = fetch(reply("Content-Encoding: gzip\r\n", &body), 1000).unwrap();

    assert_eq!(response.body.len(), 1000);
    assert!(response.truncated);
}

#[test]
fn an_empty_body_may_claim_an_encoding() {
    let response = fetch(reply("Content-Encoding: gzip\r\n", b""), 10).unwrap();

    assert!(response.body.is_empty());
}

#[test]
fn an_unknown_encoding_is_left_as_received() {
    let response = fetch(reply("Content-Encoding: mystery\r\n", b"raw"), 10).unwrap();

    assert_eq!(&response.body[..], b"raw");
}

#[test]
fn a_damaged_compressed_body_is_an_error() {
    let error = fetch(reply("Content-Encoding: gzip\r\n", b"not gzip"), 10).unwrap_err();

    assert!(error.to_string().contains("could not be decoded"), "{error}");
}

#[test]
fn a_body_cut_off_by_the_server_is_an_error() {
    let response = b"HTTP/1.1 200 OK\r\nContent-Length: 50\r\n\r\nshort".to_vec();

    assert!(matches!(fetch(response, 100), Err(HttpError::Other(_))));
}

#[test]
fn deflate_without_its_wrapper_is_decoded() {
    let text: &[u8] = b"hello hello hello";
    let raw = encoded(DeflateEncoder::new(text));
    let stacked = encoded(GzipEncoder::new(raw.as_slice()));
    for (names, body) in [("deflate", raw), ("deflate, gzip", stacked)] {
        let response = fetch(reply(&format!("Content-Encoding: {names}\r\n"), &body), 1024).unwrap();

        assert_eq!(&response.body[..], text, "{names}");
    }
}

#[test]
fn a_damaged_deflate_body_is_an_error() {
    let error = fetch(reply("Content-Encoding: deflate\r\n", b"not deflate"), 10).unwrap_err();

    assert!(error.to_string().contains("could not be decoded"), "{error}");
}
