use std::io::{self, ErrorKind};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use gpui_kit::{Context, Task};

use super::editing::Update;
use super::{ChangeOrigin, DocumentEvent, OpenDocument};
use crate::state::Snapshot;
use crate::worker::Reply;

const CHECK_INTERVAL: Duration = Duration::from_secs(1);
const SETTLE_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiskState {
    NeverSaved,
    InSync,
    Changed,
    Unreadable,
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DiskReport {
    pub state: DiskState,
    stamp: Option<Stamp>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Stamp {
    Missing,
    Written { modified: Option<SystemTime>, length: u64 },
}

impl DiskReport {
    pub fn new(state: DiskState, stamp: Option<Stamp>) -> Self {
        Self { state, stamp }
    }

    pub fn of(snapshot: &Snapshot) -> Self {
        let state = match snapshot.document.path() {
            Some(_) => DiskState::InSync,
            None => DiskState::NeverSaved,
        };
        Self::new(state, None)
    }
}

impl Stamp {
    pub fn of(path: &Path) -> io::Result<Self> {
        match std::fs::metadata(path) {
            Ok(metadata) => Ok(Self::Written {
                modified: metadata.modified().ok(),
                length: metadata.len(),
            }),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Self::Missing),
            Err(error) => Err(error),
        }
    }

    pub fn is_missing(&self) -> bool {
        *self == Self::Missing
    }
}

impl OpenDocument {
    pub fn disk_state(&self) -> DiskState {
        self.disk.state
    }

    pub fn disk_warning(&self) -> Option<DiskState> {
        let needs_attention = matches!(
            self.disk.state,
            DiskState::Changed | DiskState::Unreadable | DiskState::Missing
        );
        let is_dismissed = self.dismissed_disk.as_ref() == Some(&self.disk);
        (needs_attention && !is_dismissed).then_some(self.disk.state)
    }

    pub fn dismiss_disk_warning(&mut self, cx: &mut Context<Self>) {
        self.dismissed_disk = Some(self.disk.clone());
        self.announce(DocumentEvent::StatusChanged, cx);
    }

    pub(super) fn watch_disk(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |document, cx| {
            let mut delay = CHECK_INTERVAL;
            loop {
                cx.background_executor().timer(delay).await;
                let Ok(looking) = document.update(cx, |document, _| document.look_at_disk()) else {
                    return;
                };
                let Some(is_settled) = looking.wait().await else { return };
                delay = if is_settled { CHECK_INTERVAL } else { SETTLE_INTERVAL };
            }
        })
    }

    fn look_at_disk(&self) -> Reply<bool> {
        let may_load = !self.has_pending_source();
        let updates = self.updates.clone();
        self.worker.run(move |head| {
            let known = head.disk.clone();
            let look = head.look(may_load);
            if look.is_loaded || head.disk != known {
                let _ = updates.try_send(Update {
                    snapshot: look.is_loaded.then(|| Arc::clone(&head.current)),
                    origin: ChangeOrigin::Disk,
                    disk: head.disk.clone(),
                    done: Box::new(|| {}),
                });
            }
            look.is_settled
        })
    }

    pub(super) fn follow_disk_report(&mut self, disk: DiskReport) -> bool {
        let is_new = self.disk != disk;
        if disk.state == DiskState::InSync {
            self.dismissed_disk = None;
        }
        self.disk = disk;
        is_new
    }
}

#[cfg(test)]
#[path = "../../../tests/state/document/disk.rs"]
mod tests;
