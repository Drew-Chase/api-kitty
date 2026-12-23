use std::path::{Path, PathBuf};

use gpui_kit::{Context, Entity};
use kitten_storage::{Storage, StorageError, Timestamp};

use super::{Workspace, WorkspaceEvent};
use crate::state::OpenDocument;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentSpec {
    pub path: PathBuf,
    pub title: String,
    pub name: Option<String>,
    pub opened_at: Timestamp,
    pub endpoint_count: Option<u32>,
    pub is_missing: bool,
}

impl Workspace {
    pub fn recent(&self) -> &[RecentSpec] {
        &self.recent
    }

    pub fn forget_recent(&mut self, path: &Path, cx: &mut Context<Self>) {
        let path = path.to_owned();
        self.change_recent(move |storage| storage.forget_file(&path), cx);
    }

    pub fn refresh_recent(&self, cx: &mut Context<Self>) {
        self.change_recent(|_| Ok(()), cx);
    }

    pub(super) fn remember(&self, document: &Entity<OpenDocument>, cx: &mut Context<Self>) {
        let document = document.read(cx);
        let Some(path) = document.path().map(Path::to_owned) else {
            return;
        };
        let title = document.outline().title.clone();
        let name = document.outline().name.clone();
        let count = u32::try_from(document.outline().operations.len()).unwrap_or(u32::MAX);
        self.change_recent(
            move |storage| {
                storage.remember_file(&path, &title)?;
                storage.remember_name(&path, name.as_deref())?;
                storage.remember_endpoint_count(&path, count)
            },
            cx,
        );
    }

    fn change_recent(
        &self,
        change: impl FnOnce(&Storage) -> Result<(), StorageError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let changed = self.services.files.run(move |storage| {
            let outcome = change(storage);
            (outcome, read_recent(storage))
        });
        cx.spawn(async move |workspace, cx| {
            let Some((outcome, recent)) = changed.wait().await else {
                return;
            };
            let _ = workspace.update(cx, |workspace, cx| {
                if let Err(error) = outcome {
                    workspace.notify_error(format!("Recent files were not updated: {error}"), cx);
                }
                workspace.recent = recent;
                workspace.announce(WorkspaceEvent::RecentChanged, cx);
            });
        })
        .detach();
    }
}

fn read_recent(storage: &Storage) -> Vec<RecentSpec> {
    let files = storage.recent_files().into_iter();
    files
        .map(|file| RecentSpec {
            is_missing: file.is_missing(),
            path: file.path,
            title: file.title,
            name: file.name,
            opened_at: file.opened_at,
            endpoint_count: file.endpoint_count,
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/state/workspace/recent.rs"]
mod tests;
