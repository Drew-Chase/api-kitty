#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum NoteKind {
    SecretLeftOut,
    NeedsAttention,
    NotImported,
    Combined,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub kind: NoteKind,
    pub place: String,
    pub detail: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub requests: usize,
    pub endpoints: usize,
    pub notes: Vec<Note>,
}

impl Report {
    pub fn count(&self, kind: NoteKind) -> usize {
        self.notes.iter().filter(|note| note.kind == kind).count()
    }

    pub(crate) fn add(&mut self, kind: NoteKind, place: impl Into<String>, detail: impl Into<String>) {
        self.notes.push(Note {
            kind,
            place: place.into(),
            detail: detail.into(),
        });
    }

    pub(crate) fn tidy(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.notes
            .retain(|note| seen.insert((note.kind, note.place.clone(), note.detail.clone())));
        self.notes.sort_by_key(|note| note.kind);
    }
}
