use std::path::Path;

use serde_json::Value;

use super::{
    bru::{self, Read, Settings},
    opencollection,
};
use crate::{
    ImportError,
    collection::{Collection, Environment, Folder, Item, Request, Skipped},
    files::{DEEPEST_FOLDER, Entry, Files},
    json,
};

const YAML_ROOT: &str = "opencollection.yml";
const BRU_ROOT: &str = "bruno.json";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Style {
    Bru,
    Yaml,
}

impl Style {
    pub fn of(folder: &Path) -> Option<Self> {
        if folder.join(YAML_ROOT).is_file() {
            Some(Self::Yaml)
        } else if folder.join(BRU_ROOT).is_file() {
            Some(Self::Bru)
        } else {
            None
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Bru => ".bru files",
            Self::Yaml => "OpenCollection YAML",
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Self::Bru => ".bru",
            Self::Yaml => ".yml",
        }
    }

    fn root_settings(self) -> &'static str {
        match self {
            Self::Bru => "collection.bru",
            Self::Yaml => YAML_ROOT,
        }
    }
}

pub(crate) fn is_collection(folder: &Path) -> bool {
    Style::of(folder).is_some()
}

pub(super) fn name_of(folder: &Path, style: Style) -> Option<String> {
    let name = match style {
        Style::Bru => json::text(
            &read_json(&mut Files::within(folder), &folder.join(BRU_ROOT)).ok()?,
            "name",
        ),
        Style::Yaml => {
            let path = folder.join(YAML_ROOT);
            let value = json::yaml(&path, &crate::files::read(&path).ok()?).ok()?;
            json::text(&value["info"], "name")
        }
    };
    (!name.trim().is_empty()).then_some(name)
}

fn read_json(files: &mut Files, path: &Path) -> Result<Value, ImportError> {
    let text = files.read(path)?;
    serde_json::from_str(&text).map_err(|error| malformed(path, error.to_string()))
}

fn malformed(path: &Path, message: String) -> ImportError {
    ImportError::Malformed {
        path: path.to_owned(),
        message,
    }
}

pub(crate) fn load(root: &Path) -> Result<Collection, ImportError> {
    let style = Style::of(root).ok_or_else(|| ImportError::Unrecognized(root.to_owned()))?;
    let mut loader = Loader {
        style,
        files: Files::within(root),
        ignored: vec!["node_modules".to_owned(), ".git".to_owned()],
        skipped: Vec::new(),
    };
    loader.collection(root)
}

struct Loader {
    style: Style,
    files: Files,
    ignored: Vec<String>,
    skipped: Vec<Skipped>,
}

impl Loader {
    fn collection(&mut self, root: &Path) -> Result<Collection, ImportError> {
        let mut environments = Vec::new();
        let mut name = String::new();
        let mut version = None;
        let ignored = match self.style {
            Style::Bru => {
                let config = read_json(&mut self.files, &root.join(BRU_ROOT))?;
                name = json::text(&config, "name");
                config
            }
            Style::Yaml => {
                let path = root.join(YAML_ROOT);
                let config = json::yaml(&path, &self.files.read(&path)?)?;
                environments = opencollection::environments(&config);
                version = json::optional_text(&config["info"], "version");
                config["extensions"]["bruno"].clone()
            }
        };
        self.ignored
            .extend(json::list(&ignored, "ignore").iter().map(json::scalar));

        let settings = self.settings(&root.join(self.style.root_settings()), "Collection")?;
        if name.trim().is_empty() {
            name = settings.name;
        }
        if name.trim().is_empty() {
            name = root.file_name().unwrap_or_default().to_string_lossy().into_owned();
        }
        environments.extend(self.environments(&root.join("environments"))?);
        let items = self.items(root, "", 0)?;
        Ok(Collection {
            name,
            description: settings.description,
            version,
            auth: settings.folder.auth,
            headers: settings.folder.headers,
            variables: settings.folder.variables,
            environments,
            items,
            skipped: std::mem::take(&mut self.skipped),
        })
    }

    fn settings(&mut self, path: &Path, place: &str) -> Result<Settings, ImportError> {
        Ok(self.ordered_settings(path, place)?.item)
    }

    fn ordered_settings(&mut self, path: &Path, place: &str) -> Result<Read<Settings>, ImportError> {
        let text = if path.is_file() {
            self.files.read(path)?
        } else {
            String::new()
        };
        let mut read = match self.style {
            Style::Bru => bru::settings(&text).map_err(|message| malformed(path, message))?,
            Style::Yaml => opencollection::settings(&json::yaml(path, &text)?),
        };
        self.skip(place, std::mem::take(&mut read.left_out));
        Ok(read)
    }

    fn skip(&mut self, place: &str, left_out: Vec<String>) {
        self.skipped
            .extend(left_out.into_iter().map(|what| Skipped::new(place, what)));
    }

    fn environments(&mut self, folder: &Path) -> Result<Vec<Environment>, ImportError> {
        if !folder.is_dir() {
            return Ok(Vec::new());
        }
        let mut found = Vec::new();
        for entry in self.files.entries(folder)? {
            let Some(name) = entry
                .name
                .strip_suffix(self.style.extension())
                .filter(|_| !entry.is_folder)
            else {
                continue;
            };
            let text = self.files.read(&entry.path)?;
            found.push(match self.style {
                Style::Bru => bru::environment(&text, name).map_err(|message| malformed(&entry.path, message))?,
                Style::Yaml => opencollection::environment(&json::yaml(&entry.path, &text)?, name),
            });
        }
        Ok(found)
    }

    fn items(&mut self, folder: &Path, place: &str, depth: usize) -> Result<Vec<Item>, ImportError> {
        if depth > DEEPEST_FOLDER {
            return Err(ImportError::TooMuch(folder.to_owned()));
        }
        let mut found: Vec<(bool, f64, Item)> = Vec::new();
        for entry in self.files.entries(folder)? {
            let is_ignored = self.ignored.contains(&entry.name) || (depth == 0 && entry.name == "environments");
            if entry.is_folder && !is_ignored && !entry.name.starts_with('.') {
                found.extend(self.folder(&entry, place, depth)?);
            } else if !entry.is_folder && !is_ignored {
                found.extend(self.request(&entry, place)?);
            }
        }
        found.sort_by(|left, right| left.0.cmp(&right.0).then(left.1.total_cmp(&right.1)));
        Ok(found.into_iter().map(|(_, _, item)| item).collect())
    }

    fn folder(&mut self, entry: &Entry, place: &str, depth: usize) -> Result<Option<(bool, f64, Item)>, ImportError> {
        let place = join(place, &entry.name);
        let file = entry.path.join(format!("folder{}", self.style.extension()));
        let settings = self.ordered_settings(&file, &place)?;
        let items = self.items(&entry.path, &place, depth + 1)?;
        if items.is_empty() {
            return Ok(None);
        }
        let name = Some(settings.item.name).filter(|name| !name.trim().is_empty());
        let folder = Folder {
            name: name.unwrap_or_else(|| entry.name.clone()),
            items,
            ..settings.item.folder
        };
        Ok(Some((
            false,
            settings.order.unwrap_or(f64::MAX),
            Item::Folder(Box::new(folder)),
        )))
    }

    fn request(&mut self, entry: &Entry, place: &str) -> Result<Option<(bool, f64, Item)>, ImportError> {
        const SETTINGS: [&str; 5] = ["collection.bru", "folder.bru", "folder.yml", YAML_ROOT, "workspace.yml"];
        let name = entry.name.strip_suffix(self.style.extension());
        let Some(name) = name.filter(|_| !SETTINGS.contains(&entry.name.as_str())) else {
            return Ok(None);
        };
        let place = join(place, name);
        let text = self.files.read(&entry.path)?;
        let read = match self.style {
            Style::Bru => bru::request(&text, name).map_err(|message| message.to_string()),
            Style::Yaml => match json::yaml(&entry.path, &text) {
                Ok(value) if value.get("info").is_none() => return Ok(None),
                Ok(value) => Ok(opencollection::request(&value, name)),
                Err(ImportError::Malformed { message, .. }) => Err(message),
                Err(error) => return Err(error),
            },
        };
        let read: Read<Option<Request>> = match read {
            Ok(read) => read,
            Err(message) => {
                self.skip(&place, vec![format!("The file can't be read: {message}")]);
                return Ok(None);
            }
        };
        self.skip(&place, read.left_out);
        let order = read.order.unwrap_or(f64::MAX);
        Ok(read.item.map(|request| (true, order, Item::Request(Box::new(request)))))
    }
}

fn join(place: &str, name: &str) -> String {
    if place.is_empty() {
        name.to_owned()
    } else {
        format!("{place} / {name}")
    }
}
