use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use gpui_kit::{AppContext, AsyncApp, Context, WeakEntity};
use kitten_import::Report;
use kitten_spec::Document;

use super::{Found, Import, ImportResult, ImportStep, OpenedSpec};
use crate::file_picker::{fits_format, suggested_file_name};
use crate::state::Snapshot;

pub struct Placement {
    pub name: String,
    pub path: PathBuf,
    pub replaces_file: bool,
    document: Document,
    report: Report,
}

impl Import {
    pub fn placements(&self) -> &[Placement] {
        &self.placements
    }

    pub(super) fn keep(&mut self, found: Vec<Found>) {
        for Found { name, folder, outcome } in found {
            match outcome {
                Ok((document, report)) => {
                    let folder = folder.filter(|_| self.services.can_save_beside_sources);
                    let folder = folder.unwrap_or_else(|| self.services.collections.clone());
                    self.placements.push(Placement {
                        path: folder.join(suggested_file_name(&name, document.format())),
                        replaces_file: false,
                        name,
                        document,
                        report,
                    });
                }
                Err(error) => self.results.push(ImportResult {
                    name,
                    outcome: Err(error),
                }),
            }
        }
    }

    fn place(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        for (placement, path) in self.placements.iter_mut().zip(paths) {
            placement.path = path;
            placement.replaces_file = false;
        }
        if self.placements.is_empty() {
            self.finish(cx);
        } else {
            self.step = ImportStep::Placing;
            cx.notify();
        }
    }

    pub fn choose_place(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(placement) = self.placements.get(index) else {
            return;
        };
        let (name, format) = (placement.name.clone(), placement.document.format());
        let choosing = self.workspace.read(cx).choose_save_path(&placement.path, format);
        cx.spawn(async move |import, cx| {
            let Some(path) = choosing.await else { return };
            let checking = cx.background_spawn(async move {
                let path = std::path::absolute(&path).unwrap_or(path);
                let exists = path.exists();
                (path, exists)
            });
            let (path, exists) = checking.await;
            let _ = import.update(cx, |import, cx| {
                let is_same = import.placements.get(index).is_some_and(|known| known.name == name);
                if is_same && import.step == ImportStep::Placing {
                    import.move_to(index, path, exists, cx);
                }
            });
        })
        .detach();
    }

    fn move_to(&mut self, index: usize, path: PathBuf, exists: bool, cx: &mut Context<Self>) {
        if let Some(problem) = self.problem_with(index, &path, cx) {
            self.workspace
                .update(cx, |workspace, cx| workspace.notify_error(problem, cx));
        } else if let Some(placement) = self.placements.get_mut(index) {
            placement.path = path;
            placement.replaces_file = exists;
            cx.notify();
        }
    }

    fn problem_with(&self, index: usize, path: &Path, cx: &Context<Self>) -> Option<String> {
        let format = self.placements.get(index)?.document.format();
        let key = comparable(path);
        let mut others = self.placements.iter().enumerate().filter(|(other, _)| *other != index);
        let taken = others.find(|(_, other)| comparable(&other.path) == key);
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        if !fits_format(path, format) {
            Some(format!(
                "{file} doesn't have an extension for {format}. Choose another name."
            ))
        } else if let Some((_, other)) = taken {
            Some(format!("{} already goes to {file}. Choose another name.", other.name))
        } else if self.workspace.read(cx).is_open(path, cx) {
            Some(format!("{file} is open. Close it first, or choose another name."))
        } else {
            None
        }
    }

    pub fn choose_folder_for_all(&mut self, cx: &mut Context<Self>) {
        let choosing = self.workspace.read(cx).choose_destination();
        cx.spawn(async move |import, cx| {
            if let Some(folder) = choosing.await {
                suggest_places(&import, Some(folder), cx).await;
            }
        })
        .detach();
    }

    pub fn save_all(&mut self, cx: &mut Context<Self>) {
        if self.step != ImportStep::Placing {
            return;
        }
        let placements = std::mem::take(&mut self.placements);
        let total = placements.len();
        let workspace = self.workspace.clone();
        self.step = ImportStep::Saving { done: 0, total };
        cx.spawn(async move |import, cx| {
            for (index, placement) in placements.into_iter().enumerate() {
                let (snapshot, result) = cx.background_spawn(async move { save(placement) }).await;
                workspace.update(cx, |workspace, cx| workspace.add_imported(snapshot, cx));
                let _ = import.update(cx, |import, cx| {
                    import.results.push(result);
                    import.step = ImportStep::Saving { done: index + 1, total };
                    cx.notify();
                });
            }
            let _ = import.update(cx, |import, cx| import.finish(cx));
        })
        .detach();
        cx.notify();
    }
}

pub(super) async fn suggest_places(import: &WeakEntity<Import>, folder: Option<PathBuf>, cx: &mut AsyncApp) {
    let wanted = import.read_with(cx, |import, _| {
        let placements = import.placements.iter();
        let wanted = placements.map(|placement| match &folder {
            Some(folder) => folder.join(suggested_file_name(&placement.name, placement.document.format())),
            None => placement.path.clone(),
        });
        wanted.collect::<Vec<_>>()
    });
    let Ok(wanted) = wanted else { return };
    let count = wanted.len();
    let paths = cx.background_spawn(async move { free_paths(wanted) }).await;
    let _ = import.update(cx, |import, cx| {
        let is_waiting = matches!(import.step, ImportStep::Reading { .. } | ImportStep::Placing);
        if is_waiting && import.placements.len() == count {
            import.place(paths, cx);
        }
    });
}

fn free_paths(wanted: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut taken = HashSet::new();
    let mut free = |wanted: PathBuf| {
        let mut path = wanted.clone();
        let mut number = 2;
        while taken.contains(&comparable(&path)) || path.symlink_metadata().is_ok() {
            path = numbered(&wanted, number);
            number += 1;
        }
        taken.insert(comparable(&path));
        path
    };
    wanted.into_iter().map(&mut free).collect()
}

fn numbered(path: &Path, number: usize) -> PathBuf {
    let mut name: OsString = path.file_stem().unwrap_or_default().to_owned();
    name.push(format!("-{number}"));
    if let Some(extension) = path.extension() {
        name.push(".");
        name.push(extension);
    }
    path.with_file_name(name)
}

fn comparable(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

fn save(placement: Placement) -> (Snapshot, ImportResult) {
    let Placement {
        name,
        path,
        replaces_file,
        mut document,
        report,
    } = placement;
    let saved = write(&mut document, &path, replaces_file).map(|()| path);
    let outcome = Ok(OpenedSpec { report, saved });
    (Snapshot::new(document, 0), ImportResult { name, outcome })
}

fn write(document: &mut Document, path: &Path, replaces_file: bool) -> Result<(), String> {
    if !replaces_file && path.symlink_metadata().is_ok() {
        return Err(format!("Another file is now at {}.", path.display()));
    }
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|error| format!("{} can't be created: {error}.", folder.display()))?;
    }
    document.save_as(path).map_err(|error| error.to_string())
}

#[cfg(test)]
#[path = "../../../tests/state/import/placing.rs"]
mod tests;
