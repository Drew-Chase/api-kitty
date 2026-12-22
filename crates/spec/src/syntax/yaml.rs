use std::{borrow::Cow, collections::HashMap};

use saphyr_parser::{Event, Parser, ScalarStyle as EventStyle, ScanError, Tag};

use super::{
    Child, Collection, Key, Kind, Layout, MAX_DEPTH, Node, Scalar, ScalarStyle, Shape, SyntaxError,
    offsets::CharacterOffsets, text::skip_space_and_comments,
};

pub(super) fn parse(text: &str) -> Result<Node, SyntaxError> {
    let offsets = CharacterOffsets::new(text);
    let mut builder = Builder::new(text);
    for event in Parser::new_from_str(text) {
        let (event, span) = event.map_err(|error| describe(&offsets, &error))?;
        let start = offsets.byte_offset(span.start.index());
        let end = offsets.byte_offset(span.end.index());
        builder.accept(event, start, end.max(start))?;
    }
    Ok(builder.root.unwrap_or_else(|| Node::absent(text.len())))
}

fn describe(offsets: &CharacterOffsets, error: &ScanError) -> SyntaxError {
    let offset = offsets.byte_offset(error.marker().index());
    SyntaxError::new(offset, format!("This isn't valid YAML: {}.", error.info()))
}

struct Builder<'a> {
    text: &'a str,
    root: Option<Node>,
    open: Vec<OpenCollection>,
    documents: usize,
    anchored_text: HashMap<usize, String>,
}

struct OpenCollection {
    start: usize,
    anchor: Option<usize>,
    shape: Shape,
    layout: Layout,
    children: Vec<Child>,
    key: Option<PendingKey>,
    content: usize,
    read_until: usize,
}

struct PendingKey {
    entry_start: usize,
    key: Key,
}

impl<'a> Builder<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text,
            root: None,
            open: Vec::new(),
            documents: 0,
            anchored_text: HashMap::new(),
        }
    }

    fn accept(&mut self, event: Event<'_>, start: usize, end: usize) -> Result<(), SyntaxError> {
        match event {
            Event::DocumentStart(_) => self.start_document(start),
            Event::Scalar(text, style, anchor, tag) => {
                let node = self.scalar(text, style, anchor, tag.as_deref(), start, end);
                self.attach(node)
            }
            Event::Alias(anchor) => self.attach(Node {
                start,
                end: alias_end(self.text, start, end),
                anchor: None,
                kind: Kind::Alias(anchor),
            }),
            Event::SequenceStart(anchor, tag) => {
                let has_properties = anchor > 0 || tag.is_some();
                let is_bare_block = start == end && !has_properties;
                let start = if is_bare_block {
                    self.sequence_start(start)
                } else {
                    start
                };
                self.open(Shape::Sequence, anchor, has_properties, start)
            }
            Event::MappingStart(anchor, tag) => {
                let has_properties = anchor > 0 || tag.is_some();
                self.open(Shape::Mapping, anchor, has_properties, start)
            }
            Event::SequenceEnd | Event::MappingEnd => self.close(),
            Event::Nothing | Event::StreamStart | Event::StreamEnd | Event::DocumentEnd => Ok(()),
        }
    }

    fn start_document(&mut self, start: usize) -> Result<(), SyntaxError> {
        self.documents += 1;
        if self.documents > 1 {
            return Err(SyntaxError::new(
                start,
                "This file holds more than one YAML document. Keep only one.",
            ));
        }
        Ok(())
    }

    fn scalar(
        &mut self,
        text: Cow<'_, str>,
        style: EventStyle,
        anchor: usize,
        tag: Option<&Tag>,
        start: usize,
        end: usize,
    ) -> Node {
        let style = match style {
            EventStyle::Plain => ScalarStyle::Plain,
            EventStyle::SingleQuoted => ScalarStyle::SingleQuoted,
            EventStyle::DoubleQuoted => ScalarStyle::DoubleQuoted,
            EventStyle::Literal | EventStyle::Folded => ScalarStyle::Block,
        };
        let anchor = (anchor > 0).then_some(anchor);
        if let Some(anchor) = anchor {
            self.anchored_text.insert(anchor, text.to_string());
        }
        let is_missing = text.is_empty() && style == ScalarStyle::Plain && anchor.is_none() && tag.is_none();
        Node {
            start,
            end: match style {
                _ if is_missing => start,
                ScalarStyle::Block => block_scalar_end(self.text, start, end),
                ScalarStyle::SingleQuoted | ScalarStyle::DoubleQuoted => quoted_scalar_end(self.text, start, end),
                ScalarStyle::Plain => start + self.text[start..end].trim_end().len(),
            },
            anchor,
            kind: Kind::Scalar(Scalar {
                text: text.into_owned(),
                style,
                forced_string: tag.is_some_and(is_string_tag),
            }),
        }
    }

    fn open(&mut self, shape: Shape, anchor: usize, has_properties: bool, start: usize) -> Result<(), SyntaxError> {
        if self.open.len() >= MAX_DEPTH {
            return Err(SyntaxError::too_deep(start));
        }
        let content = if has_properties {
            skip_properties(self.text, start)
        } else {
            start
        };
        self.open.push(OpenCollection {
            start,
            anchor: (anchor > 0).then_some(anchor),
            shape,
            layout: self.layout_at(content),
            children: Vec::new(),
            key: None,
            content,
            read_until: content,
        });
        Ok(())
    }

    fn sequence_start(&self, event_start: usize) -> usize {
        let key = self.open.last().and_then(|parent| parent.key.as_ref());
        let Some(pending) = key else {
            return event_start;
        };
        let (value_from, _) = value_position(self.text, pending.key.end);
        skip_space_and_comments(self.text, value_from)
    }

    fn layout_at(&self, content: usize) -> Layout {
        let is_bracketed = self.text[content..].starts_with(['{', '[']);
        let inside_flow = self.open.last().is_some_and(|parent| parent.layout != Layout::Block);
        match (is_bracketed, inside_flow) {
            (true, _) => Layout::Flow,
            (false, true) => Layout::UnbracedPair,
            (false, false) => Layout::Block,
        }
    }

    fn close(&mut self) -> Result<(), SyntaxError> {
        let Some(collection) = self.open.pop() else {
            return Ok(());
        };
        let end = match collection.layout {
            Layout::Flow => closing_bracket_end(self.text, &collection),
            _ => collection.children.last().map_or(collection.start, Child::end),
        };
        self.attach(Node {
            start: collection.start,
            end,
            anchor: collection.anchor,
            kind: Kind::Collection(Collection {
                shape: collection.shape,
                layout: collection.layout,
                children: collection.children,
            }),
        })
    }

    fn attach(&mut self, node: Node) -> Result<(), SyntaxError> {
        let Some(parent) = self.open.last_mut() else {
            self.root = Some(node);
            return Ok(());
        };
        match (parent.shape, parent.key.take()) {
            (Shape::Sequence, _) => parent.add_item(self.text, node),
            (Shape::Mapping, Some(key)) => parent.add_entry(self.text, key, node),
            (Shape::Mapping, None) => {
                let key = read_key(&node, &self.anchored_text).ok_or_else(|| {
                    SyntaxError::new(node.start, "A key has to be plain text, not a list or an object.")
                })?;
                parent.start_entry(self.text, key);
            }
        }
        Ok(())
    }
}

impl OpenCollection {
    fn add_item(&mut self, text: &str, node: Node) {
        let is_block = self.layout == Layout::Block;
        let start = if is_block {
            skip_space_and_comments(text, self.read_until)
        } else {
            node.start
        };
        let value_from = if is_block { (start + 1).min(text.len()) } else { start };
        self.push(start, None, value_from, true, node);
    }

    fn start_entry(&mut self, text: &str, key: Key) {
        let written_from = skip_space_and_comments(text, self.read_until);
        let is_explicit = written_from < key.start && text[written_from..].starts_with('?');
        let entry_start = if is_explicit { written_from } else { key.start };
        self.key = Some(PendingKey { entry_start, key });
    }

    fn add_entry(&mut self, text: &str, pending: PendingKey, node: Node) {
        let (value_from, has_colon) = value_position(text, pending.key.end);
        self.push(pending.entry_start, Some(pending.key), value_from, has_colon, node);
    }

    fn push(&mut self, start: usize, key: Option<Key>, value_from: usize, has_colon: bool, node: Node) {
        let node = if node.is_absent() {
            Node::absent(value_from)
        } else {
            node
        };
        let child = Child {
            start,
            key,
            value_from,
            has_colon,
            node,
        };
        self.read_until = child.end();
        self.children.push(child);
    }
}

fn value_position(text: &str, key_end: usize) -> (usize, bool) {
    let after_key = skip_space_and_comments(text, key_end);
    if text[after_key..].starts_with(':') {
        (after_key + 1, true)
    } else {
        (key_end, false)
    }
}

fn read_key(node: &Node, anchored_text: &HashMap<usize, String>) -> Option<Key> {
    let (text, style) = match &node.kind {
        Kind::Scalar(scalar) => (scalar.text.clone(), scalar.style),
        Kind::Alias(anchor) => (anchored_text.get(anchor)?.clone(), ScalarStyle::Plain),
        Kind::Collection(_) => return None,
    };
    Some(Key {
        text,
        start: node.start,
        end: node.end,
        style,
    })
}

fn is_string_tag(tag: &Tag) -> bool {
    (tag.is_yaml_core_schema() && tag.suffix == "str") || (tag.handle.is_empty() && tag.suffix == "!")
}

fn skip_properties(text: &str, start: usize) -> usize {
    let mut offset = skip_space_and_comments(text, start);
    while text[offset..].starts_with(['&', '!']) {
        let length = text[offset..].find(char::is_whitespace).unwrap_or(text.len() - offset);
        offset = skip_space_and_comments(text, offset + length);
    }
    offset
}

fn alias_end(text: &str, start: usize, end: usize) -> usize {
    let written = &text[start..end];
    let ends_alias = |character: char| character.is_whitespace() || ",[]{}".contains(character);
    start + written.find(ends_alias).unwrap_or(written.len())
}

fn closing_bracket_end(text: &str, collection: &OpenCollection) -> usize {
    let last_end = collection.children.last().map(Child::end);
    let mut offset = skip_space_and_comments(text, last_end.unwrap_or(collection.content + 1));
    if text[offset..].starts_with(',') {
        offset = skip_space_and_comments(text, offset + 1);
    }
    (offset + 1).min(text.len())
}

fn quoted_scalar_end(text: &str, start: usize, end: usize) -> usize {
    let open = skip_properties(text, start);
    let bytes = text.as_bytes();
    let quote = bytes.get(open).copied().unwrap_or_default();
    let mut offset = open + 1;
    while offset < end {
        let is_escaped = match quote {
            b'"' => bytes[offset] == b'\\',
            _ => bytes[offset] == quote && bytes.get(offset + 1) == Some(&quote),
        };
        if is_escaped {
            offset += 2;
            continue;
        }
        offset += 1;
        if bytes[offset - 1] == quote {
            return offset;
        }
    }
    end
}

fn block_scalar_end(text: &str, start: usize, end: usize) -> usize {
    let written = &text[start..end];
    let header = written.lines().next().unwrap_or_default();
    let indicators = header.split(" #").next().unwrap_or_default();
    let kept = if indicators.contains('+') {
        let without_feed = written.strip_suffix('\n').unwrap_or(written);
        without_feed.strip_suffix('\r').unwrap_or(without_feed)
    } else {
        written.trim_end()
    };
    start + kept.len()
}

#[cfg(test)]
#[path = "../../tests/syntax/yaml.rs"]
mod tests;
