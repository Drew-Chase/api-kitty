use std::{collections::VecDeque, ops::Range};

const MAX_STEPS: usize = 1_000;
const MAX_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone, Debug, Default)]
pub(crate) struct History {
    done: VecDeque<TextChange>,
    undone: Vec<TextChange>,
    bytes: usize,
}

#[derive(Clone, Debug)]
struct TextChange {
    at: usize,
    removed: String,
    inserted: String,
}

impl History {
    pub fn record(&mut self, before: &str, after: &str) {
        self.forget_undone();
        let change = TextChange::between(before, after);
        self.bytes += change.size();
        self.done.push_back(change);
        while self.done.len() > MAX_STEPS || self.bytes > MAX_BYTES {
            let Some(oldest) = self.done.pop_front() else { break };
            self.bytes -= oldest.size();
        }
    }

    pub fn undo(&mut self, text: &str) -> Option<String> {
        let change = self.done.pop_back()?;
        let restored = replace(text, change.at..change.at + change.inserted.len(), &change.removed);
        self.undone.push(change);
        Some(restored)
    }

    pub fn redo(&mut self, text: &str) -> Option<String> {
        let change = self.undone.pop()?;
        let restored = replace(text, change.at..change.at + change.removed.len(), &change.inserted);
        self.done.push_back(change);
        Some(restored)
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    fn forget_undone(&mut self) {
        self.bytes -= self.undone.drain(..).map(|change| change.size()).sum::<usize>();
    }
}

impl TextChange {
    fn between(before: &str, after: &str) -> Self {
        let start = common_prefix(before, after);
        let kept_at_end = common_suffix(&before[start..], &after[start..]);
        Self {
            at: start,
            removed: before[start..before.len() - kept_at_end].to_owned(),
            inserted: after[start..after.len() - kept_at_end].to_owned(),
        }
    }

    fn size(&self) -> usize {
        self.removed.len() + self.inserted.len()
    }
}

fn replace(text: &str, range: Range<usize>, replacement: &str) -> String {
    [&text[..range.start], replacement, &text[range.end..]].concat()
}

fn common_prefix(left: &str, right: &str) -> usize {
    let mut length = left.bytes().zip(right.bytes()).take_while(|(a, b)| a == b).count();
    while !left.is_char_boundary(length) || !right.is_char_boundary(length) {
        length -= 1;
    }
    length
}

fn common_suffix(left: &str, right: &str) -> usize {
    let pairs = left.bytes().rev().zip(right.bytes().rev());
    let mut length = pairs.take_while(|(a, b)| a == b).count();
    while !left.is_char_boundary(left.len() - length) || !right.is_char_boundary(right.len() - length) {
        length -= 1;
    }
    length
}

#[cfg(test)]
#[path = "../tests/history.rs"]
mod tests;
