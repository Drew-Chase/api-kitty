use std::io;
use std::path::Path;

use reqwest::RequestBuilder;
use reqwest::header::CONTENT_LENGTH;
use reqwest::multipart::{Form, Part as FormPart};
use tokio::fs::File;

use crate::{HttpError, Part, PartValue, RequestBody};

pub(crate) async fn attach_body(builder: RequestBuilder, body: &RequestBody) -> Result<RequestBuilder, HttpError> {
    Ok(match body {
        RequestBody::Empty => builder,
        RequestBody::Text { text, .. } => builder.body(text.clone()),
        RequestBody::Form(fields) => builder.body(encode_form(fields)),
        RequestBody::Multipart(parts) => builder.multipart(multipart_form(parts).await?),
        RequestBody::File { path, .. } => attach_file(builder, path).await?,
    })
}

pub(crate) fn encode_form(fields: &[(String, String)]) -> String {
    url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields)
        .finish()
}

async fn multipart_form(parts: &[Part]) -> Result<Form, HttpError> {
    let mut form = Form::new();
    for part in parts {
        let content = match &part.value {
            PartValue::Text(text) => FormPart::text(text.clone()),
            PartValue::File(path) => file_part(path).await?,
        };
        form = form.part(part.name.clone(), content);
    }
    Ok(form)
}

async fn file_part(path: &Path) -> Result<FormPart, HttpError> {
    ensure_regular_file(path).await?;
    FormPart::file(path).await.map_err(|error| file_error(path, &error))
}

async fn attach_file(builder: RequestBuilder, path: &Path) -> Result<RequestBuilder, HttpError> {
    let length = ensure_regular_file(path).await?;
    let file = File::open(path).await.map_err(|error| file_error(path, &error))?;
    Ok(builder.header(CONTENT_LENGTH, length).body(file))
}

async fn ensure_regular_file(path: &Path) -> Result<u64, HttpError> {
    let metadata = tokio::fs::metadata(path)
        .await
        .map_err(|error| file_error(path, &error))?;
    if metadata.is_file() {
        Ok(metadata.len())
    } else {
        Err(file_error(path, &io::Error::other("it is not a regular file")))
    }
}

fn file_error(path: &Path, error: &io::Error) -> HttpError {
    HttpError::File {
        path: path.to_path_buf(),
        problem: error.to_string(),
    }
}
