use std::path::Path;
use std::time::{Duration, SystemTime};

use gpui_kit::{Context, Task};
use kitten_spec::Document;

use super::{DocumentEvent, OpenDocument};
use crate::state::Snapshot;

const CHECK_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiskState {
    NeverSaved,
    InSync,
    Changed,
    Missing,
}

#[derive(Clone, PartialEq, Eq)]
struct Stamp {
    modified: Option<SystemTime>,
    length: u64,
}

struct Look {
    stamp: Option<Stamp>,
    state: Option<DiskState>,
}

impl DiskState {
    pub(super) fn of(snapshot: &Snapshot) -> Self {
        match snapshot.document.path() {
            Some(_) => Self::InSync,
            None => Self::NeverSaved,
        }
    }

    fn compare(document: &Document) -> Option<Self> {
        let Some(path) = document.path() else {
            return Some(Self::NeverSaved);
        };
        if !path.exists() {
            return Some(Self::Missing);
        }
        match document.changed_on_disk() {
            Ok(true) => Some(Self::Changed),
            Ok(false) => Some(Self::InSync),
            Err(error) => {
                tracing::warn!(%error, "the open spec could not be compared with its file");
                None
            }
        }
    }
}

impl Stamp {
    fn of(path: &Path) -> Option<Self> {
        let metadata = std::fs::metadata(path).ok()?;
        Some(Self {
            modified: metadata.modified().ok(),
            length: metadata.len(),
        })
    }
}

impl OpenDocument {
    pub fn disk_state(&self) -> DiskState {
        self.disk
    }

    pub fn check_disk(&mut self, cx: &mut Context<Self>) {
        let checked = self.worker.run(|head| DiskState::compare(head.document()));
        cx.spawn(async move |document, cx| {
            if let Some(Some(state)) = checked.wait().await {
                let _ = document.update(cx, |document, cx| document.show_disk_state(state, cx));
            }
        })
        .detach();
    }

    pub(super) fn watch_disk(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |document, cx| {
            let mut last_stamp = None;
            loop {
                cx.background_executor().timer(CHECK_INTERVAL).await;
                let known = last_stamp.take();
                let looking = document.update(cx, |document, _| {
                    document.worker.run(move |head| look(head.document(), known))
                });
                let Ok(looking) = looking else { return };
                let Some(look) = looking.wait().await else { return };
                last_stamp = look.stamp;
                if let Some(state) = look.state {
                    let _ = document.update(cx, |document, cx| document.show_disk_state(state, cx));
                }
            }
        })
    }

    pub(super) fn show_disk_state(&mut self, state: DiskState, cx: &mut Context<Self>) {
        if self.disk != state {
            self.disk = state;
            self.announce(DocumentEvent::StatusChanged, cx);
        }
    }
}

fn look(document: &Document, known: Option<Stamp>) -> Look {
    let stamp = document.path().and_then(Stamp::of);
    let is_same_file = stamp.is_some() && stamp == known;
    Look {
        state: if is_same_file {
            None
        } else {
            DiskState::compare(document)
        },
        stamp,
    }
}

#[cfg(test)]
#[path = "../../../tests/state/document/disk.rs"]
mod tests;
