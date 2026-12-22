use std::fmt::Write;

use crate::json::shorten;

#[derive(Debug, Clone)]
pub(super) enum Segment {
    Key(String),
    Index(usize),
}

pub(super) fn render(segments: &[Segment]) -> String {
    let mut text = String::new();
    for segment in segments {
        match segment {
            Segment::Index(index) => {
                let _ = write!(text, "[{index}]");
            }
            Segment::Key(key) if is_plain(key) => {
                if !text.is_empty() {
                    text.push('.');
                }
                text.push_str(&shorten(key));
            }
            Segment::Key(key) => {
                let _ = write!(text, "[{:?}]", shorten(key));
            }
        }
    }
    text
}

fn is_plain(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .all(|character| character.is_alphanumeric() || matches!(character, '_' | '-' | '$'))
}

#[cfg(test)]
#[path = "../../tests/validate/path.rs"]
mod tests;
