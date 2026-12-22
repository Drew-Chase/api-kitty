#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineEndings {
    #[default]
    Lf,
    Crlf,
    Mixed,
}

impl LineEndings {
    pub fn of(file: &str) -> Self {
        let lines = file.matches('\n').count();
        match file.matches("\r\n").count() {
            0 => Self::Lf,
            crlf if crlf == lines => Self::Crlf,
            _ => Self::Mixed,
        }
    }

    pub fn to_editor(self, file: &str) -> String {
        match self {
            Self::Crlf => file.replace("\r\n", "\n"),
            Self::Lf | Self::Mixed => file.to_owned(),
        }
    }

    pub fn to_file(self, typed: &str) -> String {
        match self {
            Self::Lf => typed.replace("\r\n", "\n"),
            Self::Crlf => typed.replace("\r\n", "\n").replace('\n', "\r\n"),
            Self::Mixed => typed.to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hunk {
    pub start: usize,
    pub old_end: usize,
    pub new_end: usize,
}

impl Hunk {
    pub fn between(old: &str, new: &str) -> Self {
        let start = common_prefix(old, new);
        let kept = common_suffix(&old[start..], &new[start..]);
        Self {
            start,
            old_end: old.len() - kept,
            new_end: new.len() - kept,
        }
    }

    pub fn carry(&self, old: &str, new: &str, cursor: usize) -> usize {
        if cursor <= self.start {
            cursor
        } else if cursor >= self.old_end {
            cursor - self.old_end + self.new_end
        } else {
            same_place(old, new, cursor)
        }
    }

    pub fn lines_added_above(&self, old: &str, new: &str, first_visible_line: usize) -> isize {
        let changed_until = line_at(old, self.old_end);
        if changed_until >= first_visible_line {
            return 0;
        }
        line_at(new, self.new_end) as isize - changed_until as isize
    }
}

pub fn line_at(text: &str, offset: usize) -> usize {
    let before = &text.as_bytes()[..offset.min(text.len())];
    before.iter().filter(|byte| **byte == b'\n').count()
}

pub fn line_start(text: &str, line: usize) -> usize {
    if line == 0 {
        return 0;
    }
    let mut breaks = text.match_indices('\n');
    breaks.nth(line - 1).map_or(text.len(), |(index, _)| index + 1)
}

fn same_place(old: &str, new: &str, cursor: usize) -> usize {
    let line = line_at(old, cursor);
    let column = cursor - line_start(old, line);
    let start = line_start(new, line);
    let end = new[start..].find('\n').map_or(new.len(), |length| start + length);
    let mut offset = (start + column).min(end);
    while !new.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

fn common_prefix(left: &str, right: &str) -> usize {
    let pairs = left.bytes().zip(right.bytes());
    let mut length = pairs.take_while(|(a, b)| a == b).count();
    while !left.is_char_boundary(length) {
        length -= 1;
    }
    length
}

fn common_suffix(left: &str, right: &str) -> usize {
    let pairs = left.bytes().rev().zip(right.bytes().rev());
    let mut length = pairs.take_while(|(a, b)| a == b).count();
    while !left.is_char_boundary(left.len() - length) {
        length -= 1;
    }
    length
}

pub fn format_json(text: &str) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut layout = JsonLayout::new(newline);
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '"' => layout.copy_string(&mut characters),
            '{' | '[' => {
                while characters.next_if(|next| next.is_whitespace()).is_some() {}
                match characters.next_if(|next| matches!(next, '}' | ']')) {
                    Some(close) => layout.out.extend([character, close]),
                    None => layout.open(character),
                }
            }
            '}' | ']' => layout.close(character),
            ',' => layout.comma(),
            ':' => layout.out.push_str(": "),
            other if other.is_whitespace() => {}
            other => layout.out.push(other),
        }
    }
    if text.ends_with('\n') {
        layout.out.push_str(newline);
    }
    layout.out
}

struct JsonLayout {
    out: String,
    depth: usize,
    newline: &'static str,
}

impl JsonLayout {
    fn new(newline: &'static str) -> Self {
        Self {
            out: String::new(),
            depth: 0,
            newline,
        }
    }

    fn break_line(&mut self) {
        self.out.push_str(self.newline);
        self.out.extend(std::iter::repeat_n("  ", self.depth));
    }

    fn open(&mut self, bracket: char) {
        self.out.push(bracket);
        self.depth += 1;
        self.break_line();
    }

    fn close(&mut self, bracket: char) {
        self.depth = self.depth.saturating_sub(1);
        self.break_line();
        self.out.push(bracket);
    }

    fn comma(&mut self) {
        self.out.push(',');
        self.break_line();
    }

    fn copy_string(&mut self, characters: &mut impl Iterator<Item = char>) {
        self.out.push('"');
        let mut escaped = false;
        for character in characters {
            self.out.push(character);
            if character == '"' && !escaped {
                return;
            }
            escaped = character == '\\' && !escaped;
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/source_view/text.rs"]
mod tests;
