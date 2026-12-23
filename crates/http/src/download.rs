use std::io;

use async_compression::tokio::bufread::{BrotliDecoder, DeflateDecoder, GzipDecoder, ZlibDecoder};
use bytes::{Bytes, BytesMut};
use futures::TryStreamExt;
use reqwest::Response;
use reqwest::header::{CONTENT_ENCODING, HeaderMap};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncRead, AsyncReadExt, BufReader};
use tokio_util::io::StreamReader;
use url::Url;

use crate::HttpError;
use crate::classify::classify;

const CHUNK_BYTES: usize = 64 * 1024;
const MAX_STACKED_ENCODINGS: usize = 4;
const ZLIB_METHOD: u8 = 8;

type BodyReader = Box<dyn AsyncBufRead + Send + Unpin>;

#[derive(Clone, Copy)]
enum Encoding {
    Gzip,
    Brotli,
    Deflate,
}

pub(crate) struct Downloaded {
    pub body: Bytes,
    pub truncated: bool,
}

pub(crate) async fn download_body(response: Response, max_bytes: u64, url: &Url) -> Result<Downloaded, HttpError> {
    let encodings = content_encodings(response.headers());
    let stream = response.bytes_stream().map_err(io::Error::other);
    let mut reader: BodyReader = Box::new(StreamReader::new(Box::pin(stream)));
    let is_empty = reader
        .fill_buf()
        .await
        .map_err(|error| read_error(error, url))?
        .is_empty();
    if !is_empty {
        for encoding in encodings.into_iter().rev() {
            reader = decode(reader, encoding).await.map_err(|error| read_error(error, url))?;
        }
    }
    read_limited(reader, max_bytes)
        .await
        .map_err(|error| read_error(error, url))
}

fn content_encodings(headers: &HeaderMap) -> Vec<Encoding> {
    let names: Vec<String> = headers
        .get_all(CONTENT_ENCODING)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .map(|name| name.trim().to_ascii_lowercase())
        .filter(|name| !name.is_empty() && name != "identity")
        .collect();
    let encodings: Option<Vec<Encoding>> = names.iter().map(|name| encoding_named(name)).collect();
    encodings
        .filter(|encodings| encodings.len() <= MAX_STACKED_ENCODINGS)
        .unwrap_or_default()
}

fn encoding_named(name: &str) -> Option<Encoding> {
    match name {
        "gzip" | "x-gzip" => Some(Encoding::Gzip),
        "br" => Some(Encoding::Brotli),
        "deflate" => Some(Encoding::Deflate),
        _ => None,
    }
}

async fn decode(mut reader: BodyReader, encoding: Encoding) -> io::Result<BodyReader> {
    let decoded: BodyReader = match encoding {
        Encoding::Gzip => {
            let mut decoder = GzipDecoder::new(reader);
            decoder.multiple_members(true);
            Box::new(BufReader::new(decoder))
        }
        Encoding::Brotli => Box::new(BufReader::new(BrotliDecoder::new(reader))),
        Encoding::Deflate if has_zlib_wrapper(reader.fill_buf().await?) => {
            Box::new(BufReader::new(ZlibDecoder::new(reader)))
        }
        Encoding::Deflate => Box::new(BufReader::new(DeflateDecoder::new(reader))),
    };
    Ok(decoded)
}

fn has_zlib_wrapper(start: &[u8]) -> bool {
    start.first().is_none_or(|first| first & 0x0f == ZLIB_METHOD)
}

async fn read_limited(mut reader: impl AsyncRead + Unpin, max_bytes: u64) -> io::Result<Downloaded> {
    let limit = usize::try_from(max_bytes).unwrap_or(usize::MAX);
    let mut body = BytesMut::new();
    let mut chunk = vec![0; CHUNK_BYTES];
    let mut truncated = false;
    while !truncated {
        let read = reader.read(&mut chunk).await?;
        if read == 0 {
            break;
        }
        let kept = read.min(limit - body.len());
        body.extend_from_slice(&chunk[..kept]);
        truncated = kept < read;
        tokio::task::consume_budget().await;
    }
    Ok(Downloaded {
        body: body.freeze(),
        truncated,
    })
}

fn read_error(error: io::Error, url: &Url) -> HttpError {
    match error.downcast::<reqwest::Error>() {
        Ok(transport) => classify(transport, url),
        Err(decoding) => HttpError::Other(format!("the response body could not be decoded ({decoding})")),
    }
}

#[cfg(test)]
#[path = "../tests/download.rs"]
mod tests;
