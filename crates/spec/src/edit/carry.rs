use super::{
    Layout, Node,
    block::{first_attached_comment, insert_lines, owned_end},
    locate::Place,
    order::Spot,
    quoting,
    splice::Splice,
    style::Style,
};
use crate::syntax::{Child, text};

pub(super) fn copy(source: &str, style: &Style, from: &Place, target: &Node, keys: &[String]) -> Option<Vec<Splice>> {
    let (owner, _) = from.owner?;
    let child = from.child()?;
    let target = target.collection()?;
    let first = target.children.first()?;
    let is_block = owner.layout == Layout::Block && target.layout == Layout::Block;
    if !is_block || !text::starts_its_line(source, child.start) {
        return None;
    }
    let column = text::column(source, first.start);
    let (last, wrappers) = keys.split_last()?;
    let mut lines: Vec<_> = wrappers
        .iter()
        .enumerate()
        .map(|(depth, key)| {
            let indent = " ".repeat(column + depth * style.step);
            format!("{indent}{}:", quoting::key(key, style, None, false))
        })
        .collect();
    lines.extend(entry_lines(
        source,
        style,
        child,
        last,
        column + wrappers.len() * style.step,
    )?);
    Some(vec![insert_lines(
        source,
        style,
        target,
        Spot::After(target.children.len() - 1),
        &lines,
    )])
}

fn entry_lines(source: &str, style: &Style, child: &Child, key: &str, column: usize) -> Option<Vec<String>> {
    let old_key = child.key.as_ref().filter(|key| key.start == child.start)?;
    let old_column = text::column(source, child.start);
    let end = owned_end(source, child.end(), old_column);
    let indent = " ".repeat(column);
    let written_key = quoting::key(key, style, Some(old_key.style), false);
    let comments =
        &source[first_attached_comment(source, child.start, old_column)..text::line_start(source, child.start)];
    let comments = comments.lines().map(|line| shift(line, old_column, &indent));
    let mut written = source[old_key.end..end].lines();
    let first = format!("{indent}{written_key}{}", written.next().unwrap_or_default());
    let rest = written.map(|line| shift(line, old_column, &indent));
    Some(comments.chain(std::iter::once(first)).chain(rest).collect())
}

fn shift(line: &str, old_column: usize, indent: &str) -> String {
    let removable = text::indentation(line).min(old_column);
    let content = &line[removable..];
    if content.is_empty() {
        String::new()
    } else {
        format!("{indent}{content}")
    }
}
