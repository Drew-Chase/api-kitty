use serde::de::IgnoredAny;

const INDENT: &str = "  ";
const LARGEST_OUTPUT: usize = 128 * 1024 * 1024;

pub(super) fn pretty_json(body: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(body).ok()?;
    let first = text.trim_start().as_bytes().first()?;
    if !matches!(first, b'{' | b'[') {
        return None;
    }
    serde_json::from_str::<IgnoredAny>(text).ok()?;
    Printer::default().print(text)
}

#[derive(Default)]
struct Printer {
    output: String,
    depth: usize,
    in_string: bool,
    escaped: bool,
}

impl Printer {
    fn print(mut self, text: &str) -> Option<String> {
        let mut characters = text.chars().peekable();
        while let Some(character) = characters.next() {
            if self.output.len() > LARGEST_OUTPUT {
                return None;
            }
            if self.in_string {
                self.continue_string(character);
                continue;
            }
            match character {
                ' ' | '\t' | '\r' | '\n' => {}
                '{' | '[' => {
                    self.output.push(character);
                    while characters.next_if(|next| next.is_ascii_whitespace()).is_some() {}
                    match characters.next_if(|next| matches!(next, '}' | ']')) {
                        Some(close) => self.output.push(close),
                        None => self.open(),
                    }
                }
                '}' | ']' => self.close(character),
                ',' => {
                    self.output.push(',');
                    self.new_line();
                }
                ':' => self.output.push_str(": "),
                other => {
                    self.in_string = other == '"';
                    self.output.push(other);
                }
            }
        }
        Some(self.output)
    }

    fn continue_string(&mut self, character: char) {
        self.output.push(character);
        if self.escaped {
            self.escaped = false;
        } else if character == '\\' {
            self.escaped = true;
        } else if character == '"' {
            self.in_string = false;
        }
    }

    fn open(&mut self) {
        self.depth += 1;
        self.new_line();
    }

    fn close(&mut self, bracket: char) {
        self.depth = self.depth.saturating_sub(1);
        self.new_line();
        self.output.push(bracket);
    }

    fn new_line(&mut self) {
        self.output.push('\n');
        for _ in 0..self.depth {
            self.output.push_str(INDENT);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/response/pretty.rs"]
mod tests;
