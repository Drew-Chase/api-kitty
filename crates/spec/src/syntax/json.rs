use serde::de::IgnoredAny;

use super::{
    Child, Collection, Key, Kind, Layout, MAX_DEPTH, Node, Scalar, ScalarStyle, Shape, SyntaxError, scalar::number,
    text::skip_space,
};

pub(super) fn parse(text: &str) -> Result<Node, SyntaxError> {
    let start = text.len() - text.trim_start_matches('\u{feff}').len();
    if text[start..].trim().is_empty() {
        return Ok(Node::absent(text.len()));
    }
    serde_json::from_str::<IgnoredAny>(&text[start..]).map_err(|error| describe(text, start, &error))?;
    Reader { text, offset: start }.value(0)
}

fn describe(text: &str, start: usize, error: &serde_json::Error) -> SyntaxError {
    let line_offset = text[start..]
        .split_inclusive('\n')
        .take(error.line().saturating_sub(1))
        .map(str::len)
        .sum::<usize>();
    let message = error.to_string();
    let reason = message.split(" at line ").next().unwrap_or_default();
    SyntaxError::new(start + line_offset, format!("This isn't valid JSON: {reason}."))
}

struct Reader<'a> {
    text: &'a str,
    offset: usize,
}

impl Reader<'_> {
    fn value(&mut self, depth: usize) -> Result<Node, SyntaxError> {
        self.offset = skip_space(self.text, self.offset);
        if depth > MAX_DEPTH {
            return Err(SyntaxError::too_deep(self.offset));
        }
        match self.peek() {
            Some(b'{') => self.collection(Shape::Mapping, b'}', depth),
            Some(b'[') => self.collection(Shape::Sequence, b']', depth),
            Some(b'"') => self.string(),
            Some(_) => self.literal(),
            None => Err(SyntaxError::new(
                self.offset,
                "This isn't valid JSON: a value is missing.",
            )),
        }
    }

    fn collection(&mut self, shape: Shape, close: u8, depth: usize) -> Result<Node, SyntaxError> {
        let start = self.offset;
        self.offset += 1;
        let mut children = Vec::new();
        while self.next_child(close) {
            children.push(match shape {
                Shape::Mapping => self.entry(depth)?,
                Shape::Sequence => self.item(depth)?,
            });
        }
        self.offset += 1;
        let collection = Collection {
            shape,
            layout: Layout::Flow,
            children,
        };
        Ok(self.node(start, Kind::Collection(collection)))
    }

    fn next_child(&mut self, close: u8) -> bool {
        self.offset = skip_space(self.text, self.offset);
        if self.peek() == Some(b',') {
            self.offset = skip_space(self.text, self.offset + 1);
        }
        self.peek().is_some_and(|byte| byte != close)
    }

    fn entry(&mut self, depth: usize) -> Result<Child, SyntaxError> {
        let start = self.offset;
        let text = self.string_text()?;
        let key = Key {
            text,
            start,
            end: self.offset,
            style: ScalarStyle::DoubleQuoted,
        };
        self.offset = skip_space(self.text, self.offset) + 1;
        let value_from = self.offset;
        Ok(Child {
            start,
            key: Some(key),
            value_from,
            has_colon: true,
            node: self.value(depth + 1)?,
        })
    }

    fn item(&mut self, depth: usize) -> Result<Child, SyntaxError> {
        let start = self.offset;
        Ok(Child {
            start,
            key: None,
            value_from: start,
            has_colon: true,
            node: self.value(depth + 1)?,
        })
    }

    fn string(&mut self) -> Result<Node, SyntaxError> {
        let start = self.offset;
        let scalar = Scalar {
            text: self.string_text()?,
            style: ScalarStyle::DoubleQuoted,
            forced_string: true,
        };
        Ok(self.node(start, Kind::Scalar(scalar)))
    }

    fn string_text(&mut self) -> Result<String, SyntaxError> {
        let start = self.offset;
        self.offset += 1;
        while let Some(byte) = self.peek() {
            self.offset += if byte == b'\\' { 2 } else { 1 };
            if byte == b'"' {
                break;
            }
        }
        let raw = self.text.get(start..self.offset).unwrap_or_default();
        serde_json::from_str(raw)
            .map_err(|_| SyntaxError::new(start, "This isn't valid JSON: this text has a broken escape sequence."))
    }

    fn literal(&mut self) -> Result<Node, SyntaxError> {
        let start = self.offset;
        let rest = &self.text[start..];
        let length = rest
            .find(|character: char| character.is_whitespace() || ",]}".contains(character))
            .unwrap_or(rest.len());
        let text = rest[..length].to_owned();
        let is_known = matches!(text.as_str(), "true" | "false" | "null") || number(&text).is_some();
        if !is_known {
            return Err(SyntaxError::new(
                start,
                "This isn't valid JSON: this number is too large.",
            ));
        }
        self.offset += length;
        let scalar = Scalar {
            text,
            style: ScalarStyle::Plain,
            forced_string: false,
        };
        Ok(self.node(start, Kind::Scalar(scalar)))
    }

    fn node(&self, start: usize, kind: Kind) -> Node {
        Node {
            start,
            end: self.offset,
            anchor: None,
            kind,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.offset).copied()
    }
}
