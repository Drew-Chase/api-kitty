use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use futures::executor::block_on;

use crate::{HttpClient, HttpError, HttpRequest, HttpResponse};

pub(crate) const PATIENCE: Duration = Duration::from_secs(5);

pub(crate) fn get(url: impl Into<String>) -> HttpRequest {
    HttpRequest::new("GET", url)
}

pub(crate) fn send(request: HttpRequest) -> Result<HttpResponse, HttpError> {
    let client = HttpClient::new().unwrap();
    block_on(client.send(request))
}

pub(crate) struct RawServer {
    pub url: String,
    pub requests: Receiver<String>,
    pub disconnects: Receiver<()>,
}

pub(crate) enum Ending {
    Close,
    Hang,
}

pub(crate) fn raw_server(response: impl Into<Vec<u8>>, ending: Ending) -> RawServer {
    let response = response.into();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (request_sender, requests) = channel();
    let (disconnect_sender, disconnects) = channel();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _ = request_sender.send(read_head(&mut stream));
        let _ = stream.write_all(&response);
        if matches!(ending, Ending::Hang) {
            wait_for_close(&mut stream);
            let _ = disconnect_sender.send(());
        }
    });
    RawServer {
        url,
        requests,
        disconnects,
    }
}

fn read_head(stream: &mut TcpStream) -> String {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).is_ok_and(|read| read == 1) {
        head.push(byte[0]);
    }
    String::from_utf8_lossy(&head).into_owned()
}

fn wait_for_close(stream: &mut TcpStream) {
    let mut buffer = [0; 1024];
    while stream.read(&mut buffer).is_ok_and(|read| read > 0) {}
}

pub(crate) fn reply(headers: &str, body: &[u8]) -> Vec<u8> {
    let mut response = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n",
        body.len()
    )
    .into_bytes();
    response.extend_from_slice(body);
    response
}

pub(crate) fn refused_url() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    format!("http://{}", listener.local_addr().unwrap())
}
