use std::ops::Range;

use serde_json::Value;

use super::{
    Child, Collection, Kind, Node, Shape,
    order::Spot,
    render::{self, Position, Rendered},
    splice::Splice,
    style::{Notation, Style},
};
use crate::syntax::text;

pub(super) fn replace(source: &str, style: &Style, parent: &Collection, child: &Child, value: &Value) -> Vec<Splice> {
    let column = text::column(source, child.start);
    let position = match parent.shape {
        Shape::Mapping => Position::AfterKey,
        Shape::Sequence => Position::AfterDash,
    };
    if has_comments_above(source, child) {
        return replace_below_comments(source, style, parent, child, value);
    }
    let rendered = render::block_value(value, style, column, position, child.node.scalar_style());
    let extent = Extent::of(source, child, column);
    extent.fill(style, child, rendered)
}

fn has_comments_above(source: &str, child: &Child) -> bool {
    let (from, node) = (child.value_from, &child.node);
    let is_on_a_later_line = from < node.start && !text::same_line(source, from, node.start);
    let is_plainly_below = text::skip_space_and_comments(source, from) == node.start;
    if node.is_block() || !is_on_a_later_line || !is_plainly_below {
        return false;
    }
    let first_line_end = text::line_end(source, from);
    let has_comment_beside_both =
        source[from..first_line_end].contains('#') && comment_after(source, node.end).is_some();
    source[first_line_end..node.start].contains('#') || has_comment_beside_both
}

fn comment_after(source: &str, offset: usize) -> Option<usize> {
    let comment = text::skip_space(source, offset);
    let is_beside = source[comment..].starts_with('#') && text::same_line(source, offset, comment);
    is_beside.then_some(comment)
}

fn replace_below_comments(
    source: &str,
    style: &Style,
    parent: &Collection,
    child: &Child,
    value: &Value,
) -> Vec<Splice> {
    let node = &child.node;
    let column = text::column(source, child.start);
    let line_end = text::line_end(source, node.end);
    if !render::is_populated(value) {
        let rendered = render::block_value(value, style, column, Position::AfterKey, node.scalar_style());
        let body = following_lines(&rendered.body, style);
        return vec![
            Splice::replace(node.start..node.end, rendered.head),
            Splice::insert(line_end, body),
        ];
    }
    let column = match (parent.shape, value) {
        (Shape::Sequence, _) => column + 2,
        (Shape::Mapping, Value::Array(_)) => column + style.sequence_offset,
        (Shape::Mapping, _) => column + style.step,
    };
    let lines = render::collection_lines(value, style, column);
    match comment_after(source, node.end) {
        Some(comment) => vec![
            Splice::delete(node.start..comment),
            Splice::insert(line_end, following_lines(&lines, style)),
        ],
        None => vec![Splice::replace(
            text::line_start(source, node.start)..line_end,
            lines.join(style.newline),
        )],
    }
}

struct Extent {
    head: Range<usize>,
    body: Range<usize>,
}

impl Extent {
    fn of(source: &str, child: &Child, column: usize) -> Self {
        let from = child.value_from;
        let node = &child.node;
        if !node.is_block() {
            return Self::of_inline_value(source, from, node.end.max(from));
        }
        let end = owned_end(source, node.end, column);
        let first_line_end = text::line_end(source, from);
        if starts_beside_introduction(source, from, node) {
            return Self {
                head: from..end,
                body: end..end,
            };
        }
        let header_end = if text::same_line(source, from, node.start) {
            header_end(source, node.start)
        } else {
            from
        };
        Self {
            head: from..header_end,
            body: first_line_end..end,
        }
    }

    fn of_inline_value(source: &str, from: usize, end: usize) -> Self {
        let first_line_end = text::line_end(source, from);
        let is_below_a_comment = first_line_end < end && source[from..first_line_end].trim_start().starts_with('#');
        if is_below_a_comment {
            return Self {
                head: from..from,
                body: first_line_end..text::line_end(source, end),
            };
        }
        let line_end = text::line_end(source, end);
        let has_only_space_after = source[end..line_end].trim().is_empty();
        Self {
            head: from..if has_only_space_after { line_end } else { end },
            body: line_end..line_end,
        }
    }

    fn fill(self, style: &Style, child: &Child, rendered: Rendered) -> Vec<Splice> {
        let colon = if child.has_colon { "" } else { ":" };
        let space = if rendered.head.is_empty() { "" } else { " " };
        let head = format!("{colon}{space}{}", rendered.head);
        let body = following_lines(&rendered.body, style);
        if self.head.end == self.body.start {
            return vec![Splice::replace(self.head.start..self.body.end, head + &body)];
        }
        vec![Splice::replace(self.head, head), Splice::replace(self.body, body)]
    }
}

fn starts_beside_introduction(source: &str, from: usize, node: &Node) -> bool {
    match &node.kind {
        Kind::Collection(collection) => collection
            .children
            .first()
            .is_some_and(|first| text::same_line(source, from, first.start)),
        _ => false,
    }
}

fn header_end(source: &str, start: usize) -> usize {
    let line = &source[start..text::line_end(source, start)];
    let header = line.split(" #").next().unwrap_or(line);
    start + header.trim_end().len()
}

pub(super) fn following_lines(lines: &[String], style: &Style) -> String {
    lines.iter().map(|line| format!("{}{line}", style.newline)).collect()
}

pub(super) fn owned_end(source: &str, node_end: usize, owner_column: usize) -> usize {
    let mut end = text::line_end(source, node_end);
    let mut next = text::next_line(source, node_end);
    while let Some(start) = next {
        let line_end = text::line_end(source, start);
        let line = &source[start..line_end];
        let is_comment = line.trim_start().starts_with('#');
        if is_comment && text::indentation(line) > owner_column {
            end = line_end;
        } else if !line.trim().is_empty() {
            break;
        }
        next = text::next_line(source, start);
    }
    end
}

pub(super) fn insert(
    source: &str,
    style: &Style,
    parent: &Collection,
    spot: Spot,
    key: Option<&str>,
    value: &Value,
    keeps_leading_comments: bool,
) -> Vec<Splice> {
    let column = text::column(source, parent.children[0].start);
    let lines = match key {
        Some(key) => render::entry_lines(key, value, style, column),
        None => render::item_lines(value, style, column),
    };
    let commented = match spot {
        Spot::Before(index) if !keeps_leading_comments => {
            let next = parent.children[index].start;
            let starts_line = text::starts_its_line(source, next);
            let comments = first_attached_comment(source, next, column);
            (starts_line && comments < text::line_start(source, next)).then_some(comments)
        }
        _ => None,
    };
    vec![match commented {
        Some(comments) => Splice::insert(comments, lines.join(style.newline) + style.newline),
        None => insert_lines(source, style, parent, spot, &lines),
    }]
}

pub(super) fn insert_lines(source: &str, style: &Style, parent: &Collection, spot: Spot, lines: &[String]) -> Splice {
    let column = text::column(source, parent.children[0].start);
    let next = match spot {
        Spot::Before(index) => &parent.children[index],
        Spot::After(index) => {
            let previous_end = owned_end(source, parent.children[index].end(), column);
            return Splice::insert(previous_end, following_lines(lines, style));
        }
    };
    let written = lines.join(style.newline);
    let indent = " ".repeat(column);
    Splice::insert(next.start, format!("{}{}{indent}", written.trim_start(), style.newline))
}

pub(super) fn remove(
    source: &str,
    style: &Style,
    parent: &Collection,
    index: usize,
    keeps_leading_comments: bool,
) -> Vec<Splice> {
    let child = &parent.children[index];
    let column = text::column(source, child.start);
    let end = owned_end(source, child.end(), column);
    if !text::starts_its_line(source, child.start) && !text::before_on_line(source, child.start).is_empty() {
        return vec![Splice::delete(child.start..text::skip_space(source, end))];
    }
    let start = if keeps_leading_comments {
        child.start - text::before_on_line(source, child.start).len()
    } else {
        first_attached_comment(source, child.start, column)
    };
    vec![Splice::delete(whole_lines(source, start, end, !style.is_cautious))]
}

pub(super) fn first_attached_comment(source: &str, offset: usize, column: usize) -> usize {
    let mut start = text::line_start(source, offset);
    while start > 0 {
        let previous = text::line_start(source, start - 1);
        let line = &source[previous..start];
        if !line.trim_start().starts_with('#') || text::indentation(line) != column {
            break;
        }
        start = previous;
    }
    start
}

fn whole_lines(source: &str, start: usize, end: usize, may_trim_last_break: bool) -> Range<usize> {
    let Some(mut after) = text::next_line(source, end) else {
        if !may_trim_last_break {
            return start..end;
        }
        let before = &source[..start];
        let without_feed = before.strip_suffix('\n').unwrap_or(before);
        let previous_end = without_feed.strip_suffix('\r').unwrap_or(without_feed).len();
        return previous_end..end;
    };
    if follows_blank_line(source, start) {
        after = skip_blank_lines(source, after);
    }
    start..after
}

fn follows_blank_line(source: &str, start: usize) -> bool {
    start > 0 && source[text::line_start(source, start - 1)..start].trim().is_empty()
}

fn skip_blank_lines(source: &str, mut start: usize) -> usize {
    while start < source.len() {
        let next = text::next_line(source, start).unwrap_or(source.len());
        if !source[start..next].trim().is_empty() {
            break;
        }
        start = next;
    }
    start
}

pub(super) fn close_gaps(source: &str, splices: &mut [Splice]) {
    let starts_a_line = |offset: usize| text::line_start(source, offset) == offset;
    splices.sort_by_key(|splice| (splice.range.start, splice.range.end));
    let mut removed: Option<Range<usize>> = None;
    for splice in splices {
        let range = &mut splice.range;
        let is_whole_lines = splice.text.is_empty() && starts_a_line(range.start) && starts_a_line(range.end);
        removed = match removed.filter(|removed| is_whole_lines && removed.end == range.start) {
            Some(removed) => {
                if follows_blank_line(source, removed.start) {
                    range.end = skip_blank_lines(source, range.end);
                }
                Some(removed.start..range.end)
            }
            None => is_whole_lines.then(|| range.clone()),
        };
    }
}

pub(super) fn replace_root(source: &str, style: &Style, root: &Node, value: &Value) -> Vec<Splice> {
    let written = root_text(style, value);
    if !root.is_absent() {
        let end = if root.is_block() {
            owned_end(source, root.end, 0)
        } else {
            root.end
        };
        return vec![Splice::replace(root.start..end, written)];
    }
    let is_json = style.notation != Notation::Yaml;
    let needs_break = !source.is_empty() && !source.ends_with('\n') && !is_json;
    let separator = if needs_break { style.newline } else { "" };
    vec![Splice::insert(
        source.len(),
        format!("{separator}{written}{}", style.newline),
    )]
}

fn root_text(style: &Style, value: &Value) -> String {
    if style.notation == Notation::Yaml && render::is_populated(value) {
        render::collection_lines(value, style, 0).join(style.newline)
    } else {
        render::flow_value(value, style, "")
    }
}
