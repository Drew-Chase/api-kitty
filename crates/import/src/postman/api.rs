use std::sync::Arc;

use kitten_http::{Auth, HttpClient, HttpRequest, HttpResponse, Secret};
use serde_json::Value;

use super::file;
use crate::{
    ImportError, Listed, Listing, Loaded, Origin,
    json::{list, text},
};

const PAGE: usize = 100;
const MOST_PAGES: usize = 100;
const LARGEST_COLLECTION: u64 = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Region {
    #[default]
    UnitedStates,
    Europe,
}

impl Region {
    fn address(self) -> &'static str {
        match self {
            Self::UnitedStates => "https://api.postman.com",
            Self::Europe => "https://api.eu.postman.com",
        }
    }
}

#[derive(Clone)]
pub struct Client {
    http: Arc<HttpClient>,
    address: String,
    key: Secret,
}

impl Client {
    pub fn new(http: Arc<HttpClient>, region: Region, key: Secret) -> Self {
        Self {
            http,
            address: region.address().to_owned(),
            key,
        }
    }

    pub fn at(self, address: impl Into<String>) -> Self {
        Self {
            address: address.into(),
            ..self
        }
    }

    pub async fn list(&self) -> Result<Listing, ImportError> {
        let mut collections: Vec<Listed> = Vec::new();
        for page in 0..MOST_PAGES {
            let query = [("limit", PAGE), ("offset", page * PAGE)];
            let query = query.map(|(name, value)| (name.to_owned(), value.to_string()));
            let answer = self.get("/collections", query.to_vec()).await?;
            if !answer.get("collections").is_some_and(Value::is_array) {
                return Err(ImportError::PostmanAnswer);
            }
            let found = list(&answer, "collections");
            let known = collections.len();
            for collection in found.iter().filter_map(listed) {
                if !collections.iter().any(|known| known.origin == collection.origin) {
                    collections.push(collection);
                }
            }
            if found.len() < PAGE || collections.len() == known {
                break;
            }
        }
        collections.sort_by_key(|collection| collection.name.to_lowercase());
        Ok(Listing {
            is_installed: true,
            collections,
            missing: 0,
        })
    }

    pub async fn fetch(&self, uid: &str) -> Result<Loaded, ImportError> {
        if !is_plain_id(uid) {
            return Err(ImportError::PostmanAnswer);
        }
        let answer = self.get(&format!("/collections/{uid}"), Vec::new()).await?;
        let collection = file::read(&answer).ok_or(ImportError::PostmanAnswer)?;
        Ok(Loaded::from_postman(collection))
    }

    async fn get(&self, path: &str, query: Vec<(String, String)>) -> Result<Value, ImportError> {
        let mut request = HttpRequest::new("GET", format!("{}{path}", self.address));
        request.query = query;
        request.options.max_body_bytes = LARGEST_COLLECTION;
        request.options.follow_redirects = false;
        request.auth = vec![Auth::Header {
            name: "X-API-Key".to_owned(),
            value: self.key.clone(),
        }];
        read(&self.http.send(request).await?)
    }
}

fn read(response: &HttpResponse) -> Result<Value, ImportError> {
    match response.status {
        200..=299 if response.truncated => Err(ImportError::PostmanTooLarge),
        200..=299 => serde_json::from_slice(&response.body).map_err(|_| ImportError::PostmanAnswer),
        401 | 403 => Err(ImportError::KeyRejected),
        429 => Err(ImportError::RateLimited),
        status => Err(ImportError::PostmanStatus(status)),
    }
}

fn is_plain_id(uid: &str) -> bool {
    !uid.is_empty()
        && uid
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
}

fn listed(value: &Value) -> Option<Listed> {
    let uid = [text(value, "uid"), text(value, "id")]
        .into_iter()
        .find(|id| is_plain_id(id))?;
    let updated = text(value, "updatedAt");
    let day = updated.split('T').next().unwrap_or_default();
    Some(Listed {
        name: text(value, "name"),
        detail: if day.is_empty() {
            "Postman".to_owned()
        } else {
            format!("Changed {day}")
        },
        origin: Origin::Postman(uid),
    })
}

#[cfg(test)]
#[path = "../../tests/postman/api.rs"]
mod tests;
