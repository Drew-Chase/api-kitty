use std::path::{Path, PathBuf};

use kitten_spec::{Document, Format};
use serde_json::Value;

use crate::{
    ImportError, Imported, NoteKind, Report, bruno, collection::Collection, convert::convert, files, insomnia, json,
    postman,
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Origin {
    BrunoFolder(PathBuf),
    InsomniaData { folder: PathBuf, workspace: String },
    Postman(String),
    File(PathBuf),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub name: String,
    pub detail: String,
    pub origin: Origin,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub is_installed: bool,
    pub collections: Vec<Listed>,
    pub missing: usize,
}

pub struct Loaded {
    content: Content,
    is_from_postman: bool,
}

enum Content {
    Collection(Box<Collection>),
    Spec {
        name: String,
        source: SpecSource,
        requests: usize,
    },
}

pub(crate) enum SpecSource {
    Text(String),
    Value(Value),
}

impl Origin {
    pub fn folder(&self) -> Option<&Path> {
        match self {
            Self::BrunoFolder(folder) | Self::InsomniaData { folder, .. } => Some(folder),
            Self::File(path) => path.parent(),
            Self::Postman(_) => None,
        }
    }
}

impl Loaded {
    fn new(content: Content) -> Self {
        Self {
            content,
            is_from_postman: false,
        }
    }

    pub(crate) fn collection(collection: Collection) -> Self {
        Self::new(Content::Collection(Box::new(collection)))
    }

    pub(crate) fn spec(name: String, source: SpecSource, requests: usize) -> Self {
        Self::new(Content::Spec { name, source, requests })
    }

    pub(crate) fn from_postman(collection: Collection) -> Self {
        Self {
            is_from_postman: true,
            ..Self::collection(collection)
        }
    }

    pub fn is_from_postman(&self) -> bool {
        self.is_from_postman
    }

    pub fn name(&self) -> &str {
        match &self.content {
            Content::Collection(collection) => &collection.name,
            Content::Spec { name, .. } => name,
        }
    }

    pub fn convert(&self, format: Format) -> Result<Imported, ImportError> {
        match &self.content {
            Content::Collection(collection) => convert(collection, format),
            Content::Spec { name, source, requests } => open_spec(name, source, *requests, format),
        }
    }
}

fn open_spec(name: &str, source: &SpecSource, requests: usize, format: Format) -> Result<Imported, ImportError> {
    let document = match source {
        SpecSource::Text(text) => {
            let is_json = text.trim_start().starts_with('{');
            Document::imported_text(text.clone(), if is_json { Format::Json } else { Format::Yaml })?
        }
        SpecSource::Value(value) if value.get("swagger").is_some() => {
            return Err(kitten_spec::SpecError::Swagger2.into());
        }
        SpecSource::Value(value) => Document::imported(value.clone(), format)?,
    };
    let document = named(document, name)?;
    let mut report = Report {
        endpoints: document.operations().len(),
        ..Report::default()
    };
    if requests > 0 {
        let detail = format!("{requests} saved requests, because the OpenAPI document next to them was used instead");
        report.add(NoteKind::NotImported, name, detail);
    }
    Ok(Imported {
        name: name.to_owned(),
        document,
        report,
    })
}

fn named(mut document: Document, name: &str) -> Result<Document, ImportError> {
    if document.syntax_error().is_some() || !document.value().is_object() {
        return Ok(document);
    }
    document.set_name(name)?;
    Ok(Document::imported_text(document.text(), document.format())?)
}

pub fn find_bruno(config: &Path) -> Listing {
    bruno::find(&config.join("bruno"))
}

pub fn find_insomnia(config: &Path) -> Result<Listing, ImportError> {
    insomnia::find(&config.join("Insomnia"))
}

pub fn load(origin: &Origin) -> Result<Vec<Loaded>, ImportError> {
    match origin {
        Origin::BrunoFolder(folder) => bruno::load(folder).map(|collection| vec![Loaded::collection(collection)]),
        Origin::InsomniaData { folder, workspace } => insomnia::load(folder, workspace).map(|loaded| vec![loaded]),
        Origin::Postman(uid) => Err(ImportError::Unrecognized(uid.into())),
        Origin::File(path) => load_file(path),
    }
}

fn load_file(path: &Path) -> Result<Vec<Loaded>, ImportError> {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let is_bruno_part = name.ends_with(".bru") || name == "bruno.json";
    if (is_bruno_part || name == "opencollection.yml")
        && let Some(folder) = path.parent().filter(|folder| bruno::is_collection(folder))
    {
        return bruno::load(folder).map(|collection| vec![Loaded::collection(collection)]);
    }
    let text = files::read(path)?;
    let value = match text.trim_start().starts_with('{') {
        true => serde_json::from_str(&text).map_err(|error| ImportError::Malformed {
            path: path.to_owned(),
            message: error.to_string(),
        })?,
        false => json::yaml(path, &text)?,
    };
    read_export(&value).ok_or_else(|| ImportError::Unrecognized(path.to_owned()))
}

fn read_export(value: &Value) -> Option<Vec<Loaded>> {
    if let Some(collection) = postman::read(value) {
        return Some(vec![Loaded::from_postman(collection)]);
    }
    if let Some(collection) = bruno::read_bundle(value) {
        return Some(vec![Loaded::collection(collection)]);
    }
    insomnia::read_export(value).filter(|loaded| !loaded.is_empty())
}

#[cfg(test)]
#[path = "../tests/source.rs"]
mod tests;
