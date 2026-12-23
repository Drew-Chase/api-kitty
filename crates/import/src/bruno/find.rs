use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;

use super::folder::{Style, name_of};
use crate::{
    Listed, Listing, Origin, files,
    json::{self, list, scalar, text},
};

pub(crate) fn find(data: &Path) -> Listing {
    if !data.is_dir() {
        return Listing::default();
    }
    let preferences = read_json(&data.join("preferences.json"));
    let snapshot = read_json(&data.join("ui-state-snapshot.json"));
    let mut folders = Vec::new();
    for workspace in workspaces(data, &preferences, &snapshot) {
        folders.extend(collections_of(&workspace));
    }
    folders.extend(
        list(&preferences, "lastOpenedCollections")
            .iter()
            .map(scalar)
            .map(PathBuf::from),
    );
    let shown = list(&snapshot, "collections").iter();
    folders.extend(shown.map(|collection| PathBuf::from(text(collection, "pathname"))));

    let mut listing = Listing {
        is_installed: true,
        ..Listing::default()
    };
    let mut seen = HashSet::new();
    for folder in folders.into_iter().filter(|folder| folder.is_absolute()) {
        let real = fs::canonicalize(&folder).unwrap_or_else(|_| comparable(&folder));
        if !seen.insert(real) {
            continue;
        }
        match Style::of(&folder) {
            Some(style) => listing.collections.push(listed(folder, style)),
            None => listing.missing += 1,
        }
    }
    listing
        .collections
        .sort_by_key(|collection| collection.name.to_lowercase());
    listing
}

fn comparable(folder: &Path) -> PathBuf {
    folder.components().collect()
}

fn listed(folder: PathBuf, style: Style) -> Listed {
    let folder = comparable(&folder);
    let folder_name = || folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
    Listed {
        name: name_of(&folder, style).unwrap_or_else(folder_name),
        detail: format!("{} · {}", folder.display(), style.label()),
        origin: Origin::BrunoFolder(folder),
    }
}

fn read_json(path: &Path) -> Value {
    let read = files::read(path).ok();
    read.and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn workspaces(data: &Path, preferences: &Value, snapshot: &Value) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(data).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with("default-workspace") {
            found.push(entry.path());
        }
    }
    let chosen = text(&preferences["preferences"]["general"], "defaultWorkspacePath");
    found.push(PathBuf::from(chosen));
    let opened = list(&preferences["workspaces"], "lastOpenedWorkspaces").iter();
    let opened = opened.chain(list(preferences, "lastOpenedWorkspaces"));
    found.extend(opened.map(scalar).map(PathBuf::from));
    let shown = list(snapshot, "workspaces").iter();
    found.extend(shown.map(|workspace| PathBuf::from(text(workspace, "pathname"))));
    found.retain(|workspace| workspace.is_absolute());
    found.sort();
    found.dedup();
    found
}

fn collections_of(workspace: &Path) -> Vec<PathBuf> {
    let path = workspace.join("workspace.yml");
    let Some(value) = files::read(&path).ok().and_then(|text| json::yaml(&path, &text).ok()) else {
        return Vec::new();
    };
    let paths = list(&value, "collections")
        .iter()
        .map(|collection| text(collection, "path"));
    paths
        .filter(|path| !path.is_empty())
        .map(|path| workspace.join(path))
        .collect()
}

#[cfg(test)]
#[path = "../../tests/bruno/find.rs"]
mod tests;
