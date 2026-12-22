use kitten_storage::HistoryEntry;

use crate::request::ActiveServer;

const CANCELLED_MARK: &str = "cancelled";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Status(u16),
    Cancelled,
    Failed,
}

impl Outcome {
    pub fn of(entry: &HistoryEntry) -> Self {
        match (entry.status, &entry.error) {
            (Some(status), _) => Self::Status(status),
            (None, Some(error)) if error.contains(CANCELLED_MARK) => Self::Cancelled,
            (None, _) => Self::Failed,
        }
    }

    pub fn text(self) -> String {
        match self {
            Self::Status(status) => status.to_string(),
            Self::Cancelled => "Cancelled".to_owned(),
            Self::Failed => "Failed".to_owned(),
        }
    }
}

pub fn server_name<'a>(address: &'a str, known: &'a [ActiveServer]) -> &'a str {
    let server = known.iter().find(|server| server.secret_scope() == address);
    server.map_or(address, |server| &server.label)
}

pub fn matching(history: &[HistoryEntry], known: &[ActiveServer], filter: &str) -> Vec<usize> {
    let terms: Vec<String> = filter.split_whitespace().map(str::to_lowercase).collect();
    let is_match = |entry: &HistoryEntry| {
        if terms.is_empty() {
            return true;
        }
        let outcome = Outcome::of(entry).text();
        let fields = [
            entry.method.as_str(),
            entry.path.as_str(),
            outcome.as_str(),
            server_name(&entry.server, known),
            entry.server.as_str(),
            entry.error.as_deref().unwrap_or_default(),
        ];
        let fields = fields.map(str::to_lowercase);
        terms.iter().all(|term| fields.iter().any(|field| field.contains(term)))
    };
    let entries = history.iter().enumerate();
    entries
        .filter(|(_, entry)| is_match(entry))
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/screens/history/entries.rs"]
mod tests;
