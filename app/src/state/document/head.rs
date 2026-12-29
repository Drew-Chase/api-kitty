use std::sync::Arc;

use kitten_spec::{DiskChange, Document, SpecError};

use super::ChangeOrigin;
use super::disk::{DiskReport, DiskState, Stamp};
use crate::state::Snapshot;

pub(super) struct Head {
    pub current: Arc<Snapshot>,
    pub disk: DiskReport,
    seen: Option<Stamp>,
    is_checked: bool,
    replaced: Option<Replaced>,
    is_typed_over_reload: bool,
}

struct Replaced {
    at_revision: u64,
    saved_text: String,
}

pub(super) struct Look {
    pub is_settled: bool,
    pub is_loaded: bool,
}

impl Look {
    const UNSETTLED: Self = Self {
        is_settled: false,
        is_loaded: false,
    };
    const SETTLED: Self = Self {
        is_settled: true,
        is_loaded: false,
    };
}

impl Head {
    pub fn new(current: Arc<Snapshot>) -> Self {
        Self {
            disk: DiskReport::of(&current),
            current,
            seen: None,
            is_checked: false,
            replaced: None,
            is_typed_over_reload: false,
        }
    }

    pub fn apply<T, E>(&mut self, change: impl FnOnce(&mut Document) -> Result<T, E>) -> Result<T, E> {
        let mut next = self.current.document.clone();
        let outcome = change(&mut next)?;
        self.adopt(next);
        Ok(outcome)
    }

    fn adopt(&mut self, next: Document) {
        let is_edited = next.text() != self.current.document.text();
        let revision = self.current.revision + u64::from(is_edited);
        self.current = Arc::new(Snapshot::new(next, revision));
    }

    fn adopt_from_disk(&mut self, next: Document) {
        let before = Arc::clone(&self.current);
        self.adopt(next);
        if self.current.revision != before.revision {
            self.replaced = Some(Replaced {
                at_revision: self.current.revision,
                saved_text: before.document.saved_text().to_owned(),
            });
        }
    }

    pub fn type_source(&mut self, text: String, typed_over: u64) {
        let replaced = self.replaced.take_if(|replaced| typed_over < replaced.at_revision);
        let Some(replaced) = replaced else {
            let _ = self.apply(|spec| {
                spec.set_text(text);
                Ok::<_, SpecError>(())
            });
            return;
        };
        let _ = self.apply(|spec| {
            spec.set_text_over(text, replaced.saved_text.clone());
            Ok::<_, SpecError>(())
        });
        self.replaced = Some(replaced);
        self.disk.state = DiskState::Changed;
        self.is_typed_over_reload = true;
    }

    pub fn origin_or(&mut self, origin: ChangeOrigin) -> ChangeOrigin {
        match std::mem::take(&mut self.is_typed_over_reload) {
            true => ChangeOrigin::Disk,
            false => origin,
        }
    }

    pub fn write(&mut self, write: impl FnOnce(&mut Document) -> Result<(), SpecError>) -> Result<(), SpecError> {
        let outcome = self.apply(write);
        match &outcome {
            Ok(()) => self.now_in_sync(),
            Err(SpecError::ChangedOnDisk(path)) => {
                let stamp = Stamp::of(path).ok();
                self.disk = DiskReport::new(DiskState::Changed, stamp);
            }
            Err(_) => {}
        }
        outcome
    }

    pub fn reload(&mut self) -> Result<(), SpecError> {
        let mut next = self.current.document.clone();
        next.reload()?;
        self.adopt_from_disk(next);
        self.now_in_sync();
        Ok(())
    }

    fn now_in_sync(&mut self) {
        self.disk = DiskReport::new(DiskState::InSync, None);
        self.seen = None;
        self.is_checked = false;
    }

    pub fn look(&mut self, may_load: bool) -> Look {
        let Some(path) = self.current.document.path().map(ToOwned::to_owned) else {
            return Look::SETTLED;
        };
        let Ok(stamp) = Stamp::of(&path) else {
            return Look::SETTLED;
        };
        if self.seen.as_ref() != Some(&stamp) {
            self.seen = Some(stamp);
            self.is_checked = false;
            return Look::UNSETTLED;
        }
        let could_load_now = may_load && self.disk.state == DiskState::Changed && !self.current.is_dirty;
        if self.is_checked && !could_load_now {
            return Look::SETTLED;
        }
        if stamp.is_missing() {
            return self.checked(DiskState::Missing, stamp);
        }
        let mut next = self.current.document.clone();
        let followed = if may_load {
            next.follow_disk()
        } else {
            next.changed_on_disk().map(|is_changed| match is_changed {
                true => DiskChange::HeldBack,
                false => DiskChange::None,
            })
        };
        if Stamp::of(&path).ok().as_ref() != Some(&stamp) {
            self.seen = None;
            return Look::UNSETTLED;
        }
        match followed {
            Ok(DiskChange::None) => self.checked(DiskState::InSync, stamp),
            Ok(DiskChange::HeldBack) => self.checked(DiskState::Changed, stamp),
            Ok(DiskChange::Loaded) => {
                self.adopt_from_disk(next);
                self.checked(DiskState::InSync, stamp);
                Look {
                    is_settled: true,
                    is_loaded: true,
                }
            }
            Err(error) => {
                if self.disk.state != DiskState::Unreadable {
                    tracing::warn!(%error, "a change to the open spec could not be loaded");
                }
                let may_work_later = matches!(error, SpecError::Read { .. });
                let look = self.checked(DiskState::Unreadable, stamp);
                self.is_checked = !may_work_later;
                look
            }
        }
    }

    fn checked(&mut self, state: DiskState, stamp: Stamp) -> Look {
        let is_worth_noting = state != DiskState::InSync;
        self.disk = DiskReport::new(state, is_worth_noting.then_some(stamp));
        self.is_checked = true;
        Look::SETTLED
    }
}

#[cfg(test)]
#[path = "../../../tests/state/document/head.rs"]
mod tests;
