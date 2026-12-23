use serde_json::Value;

use super::{
    Child, Collection,
    order::Spot,
    quoting, render,
    splice::Splice,
    style::{Notation, Spacing, Style},
};
use crate::syntax::text;

pub(super) fn replace(source: &str, style: &Style, child: &Child, value: &Value) -> Splice {
    let node = &child.node;
    let written = if render::is_populated(value) && !was_populated_on_one_line(source, child) {
        render::flow_value(value, style, line_indent(source, child.start))
    } else {
        render::inline(value, style, node.scalar_style(), true)
    };
    if !node.is_absent() {
        return Splice::replace(node.start..node.end, written);
    }
    let introduction = if child.has_colon { " " } else { ": " };
    Splice::insert(child.value_from, format!("{introduction}{written}"))
}

fn was_populated_on_one_line(source: &str, child: &Child) -> bool {
    let node = &child.node;
    let was_populated = node
        .collection()
        .is_some_and(|collection| !collection.children.is_empty());
    was_populated && text::same_line(source, node.start, node.end)
}

fn line_indent(source: &str, offset: usize) -> &str {
    let before = text::before_on_line(source, offset);
    &before[..before.len() - before.trim_start().len()]
}

pub(super) fn insert(
    source: &str,
    style: &Style,
    parent: &Collection,
    spot: Spot,
    key: Option<&str>,
    value: &Value,
) -> Vec<Splice> {
    let first = &parent.children[0];
    let is_one_per_line = text::starts_its_line(source, first.start);
    let indent = line_indent(source, first.start);
    let written = if is_one_per_line {
        render::flow_value(value, style, indent)
    } else {
        render::inline(value, style, None, true)
    };
    let written = match key {
        Some(key) => format!("{}{}{written}", quoting::key(key, style, None, true), colon(style)),
        None => written,
    };
    let separator = if is_one_per_line {
        format!("{}{indent}", style.newline)
    } else {
        gap(style).to_owned()
    };
    vec![match spot {
        Spot::Before(index) => Splice::insert(parent.children[index].start, format!("{written},{separator}")),
        Spot::After(index) => Splice::insert(parent.children[index].end(), format!(",{separator}{written}")),
    }]
}

fn is_minified(style: &Style) -> bool {
    matches!(
        style.notation,
        Notation::Json {
            spacing: Spacing::Minified,
            ..
        }
    )
}

fn colon(style: &Style) -> &'static str {
    if is_minified(style) { ":" } else { ": " }
}

fn gap(style: &Style) -> &'static str {
    if is_minified(style) { "" } else { " " }
}

pub(super) fn remove(source: &str, parent: &Collection, index: usize) -> Vec<Splice> {
    let child = &parent.children[index];
    if let Some(next) = parent.children.get(index + 1) {
        return vec![Splice::delete(child.start..next.start)];
    }
    let previous_end = parent.children[index - 1].end();
    let has_comment_between = source[previous_end..child.start].contains('#');
    let start = if has_comment_between { child.start } else { previous_end };
    vec![Splice::delete(start..child.end())]
}
