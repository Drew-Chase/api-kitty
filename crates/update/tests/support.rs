use std::collections::HashMap;
use std::io::{BufRead, BufReader, Cursor, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::ReleaseSource;

pub struct FakeGithub {
    pub source: ReleaseSource,
}

pub struct FakeRelease {
    pub version: &'static str,
    pub files: Vec<(String, Vec<u8>)>,
}

impl FakeRelease {
    pub fn new(version: &'static str) -> Self {
        Self {
            version,
            files: Vec::new(),
        }
    }

    pub fn file(mut self, name: impl Into<String>, content: Vec<u8>) -> Self {
        self.files.push((name.into(), content));
        self
    }

    pub fn with_checksums(self) -> Self {
        let lines = self.files.iter().map(|(name, content)| {
            let digest: String = Sha256::digest(content)
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            format!("{digest}  {name}\n")
        });
        let checksums = lines.collect::<String>().into_bytes();
        self.file("SHA256SUMS.txt", checksums)
    }
}

impl FakeGithub {
    pub fn start(releases: Vec<FakeRelease>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let pages = Arc::new(pages(&url, releases));
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let pages = Arc::clone(&pages);
                thread::spawn(move || answer(stream, &pages));
            }
        });
        Self {
            source: ReleaseSource::github("cats", "kitten").at(url),
        }
    }
}

fn pages(url: &str, releases: Vec<FakeRelease>) -> HashMap<String, Vec<u8>> {
    let mut pages = HashMap::new();
    let mut listing = Vec::new();
    for FakeRelease { version, files } in releases {
        let assets = files
            .iter()
            .map(|(name, _)| json!({ "name": name, "url": format!("{url}/files/{version}/{name}") }));
        let release = json!({
            "tag_name": format!("v{version}"),
            "name": format!("v{version}"),
            "created_at": "2026-12-22T10:00:00Z",
            "published_at": "2026-12-22T10:00:00Z",
            "body": format!("Notes for {version}"),
            "html_url": format!("https://github.com/cats/kitten/releases/tag/v{version}"),
            "assets": assets.collect::<Vec<_>>(),
        });
        pages.insert(
            format!("/repos/cats/kitten/releases/tags/v{version}"),
            release.to_string().into_bytes(),
        );
        listing.push(release);
        for (name, content) in files {
            pages.insert(format!("/files/{version}/{name}"), content);
        }
    }
    pages.insert(
        "/repos/cats/kitten/releases".to_owned(),
        Value::Array(listing).to_string().into_bytes(),
    );
    pages
}

fn answer(mut stream: TcpStream, pages: &HashMap<String, Vec<u8>>) {
    let mut lines = BufReader::new(stream.try_clone().unwrap())
        .lines()
        .map_while(Result::ok);
    let request = lines.next().unwrap_or_default();
    let _ = lines.find(String::is_empty);
    let target = request.split(' ').nth(1).unwrap_or_default();
    let path = target.split('?').next().unwrap_or_default();
    let (status, body) = match pages.get(path) {
        Some(body) => ("200 OK", body.as_slice()),
        None => ("404 Not Found", &b"{}"[..]),
    };
    let length = body.len();
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n"
    );
    let _ = stream.write_all(body);
}

pub fn tarball(path: &str, content: &[u8]) -> Vec<u8> {
    let compressed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut archive = tar::Builder::new(compressed);
    let mut header = tar::Header::new_gnu();
    header.set_size(content.len() as u64);
    header.set_mode(0o755);
    archive.append_data(&mut header, path, content).unwrap();
    archive.into_inner().unwrap().finish().unwrap()
}

pub fn zipped(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (path, content) in files {
        let options = zip::write::SimpleFileOptions::default().unix_permissions(0o755);
        archive.start_file(*path, options).unwrap();
        archive.write_all(content).unwrap();
    }
    archive.finish().unwrap().into_inner()
}
