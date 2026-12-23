use std::collections::HashSet;
use std::path::PathBuf;

use kitten_import::{NoteKind, Report};

use crate::state::ImportResult;

const KINDS: [NoteKind; 4] = [
    NoteKind::NeedsAttention,
    NoteKind::SecretLeftOut,
    NoteKind::NotImported,
    NoteKind::Combined,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Collection {
        name: String,
        summary: String,
        file: Option<Result<String, String>>,
        failed: bool,
    },
    Group {
        result: usize,
        kind: NoteKind,
        count: usize,
        expanded: bool,
    },
    Note {
        place: String,
        detail: String,
    },
}

pub fn title(kind: NoteKind) -> &'static str {
    match kind {
        NoteKind::NeedsAttention => "To check",
        NoteKind::SecretLeftOut => "Secrets left out",
        NoteKind::NotImported => "Not imported",
        NoteKind::Combined => "Joined requests",
    }
}

pub fn lines(results: &[ImportResult], expanded: &HashSet<(usize, NoteKind)>) -> Vec<Line> {
    let mut lines = Vec::new();
    for (index, result) in results.iter().enumerate() {
        let (summary, file, notes) = match &result.outcome {
            Ok(opened) => {
                let report = &opened.report;
                (summary(report), Some(file(&opened.saved)), report.notes.as_slice())
            }
            Err(error) => (error.clone(), None, [].as_slice()),
        };
        lines.push(Line::Collection {
            name: result.name.clone(),
            summary,
            file,
            failed: result.outcome.is_err(),
        });
        for kind in KINDS {
            let of_kind = || notes.iter().filter(|note| note.kind == kind);
            let count = of_kind().count();
            if count == 0 {
                continue;
            }
            let expanded = expanded.contains(&(index, kind));
            lines.push(Line::Group {
                result: index,
                kind,
                count,
                expanded,
            });
            if expanded {
                lines.extend(of_kind().map(|note| Line::Note {
                    place: note.place.clone(),
                    detail: note.detail.clone(),
                }));
            }
        }
    }
    lines
}

fn file(saved: &Result<PathBuf, String>) -> Result<String, String> {
    match saved {
        Ok(path) => Ok(format!("Saved to {}", path.display())),
        Err(problem) => Err(format!("Open, but not saved. {problem}")),
    }
}

fn summary(report: &Report) -> String {
    let endpoints = counted(report.endpoints, "endpoint");
    if report.requests == 0 || report.requests == report.endpoints {
        endpoints
    } else {
        format!("{endpoints} from {}", counted(report.requests, "request"))
    }
}

pub fn counted(count: usize, thing: &str) -> String {
    match count {
        1 => format!("1 {thing}"),
        count => format!("{count} {thing}s"),
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/import/report.rs"]
mod tests;
