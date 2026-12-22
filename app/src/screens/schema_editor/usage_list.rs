use std::sync::Arc;

use gpui_kit::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use kitten_ui::prelude::*;

use super::model::clip;
use super::model::usage::{Place, Usage};
use super::panel::SchemaPanel;

pub fn usage_section(
    found: Option<&Arc<[Usage]>>,
    shown: usize,
    has_syntax_error: bool,
    cx: &Context<SchemaPanel>,
) -> AnyElement {
    let muted = cx.colors().muted;
    let list = section("Used by", cx);
    let Some(usages) = found else {
        return list.child(note("Looking for uses").color(muted)).into_any_element();
    };
    if usages.is_empty() {
        let text = if has_syntax_error {
            "Nothing used this before the syntax error"
        } else {
            "Nothing uses this schema yet"
        };
        return list.child(note(text).color(muted)).into_any_element();
    }
    let rows = usages.iter().take(shown).enumerate();
    let hidden = usages.len().saturating_sub(shown);
    let more = (hidden > 0).then(|| {
        line().child(
            Button::new("more-uses", format!("Show more ({hidden} left)"))
                .on_click(cx.listener(|panel, _, _, cx| panel.show_more_usages(cx))),
        )
    });
    list.gap(px(2.))
        .children(rows.map(|(index, usage)| usage_row(index, usage, cx)))
        .children(more)
        .into_any_element()
}

fn usage_row(index: usize, usage: &Usage, cx: &Context<SchemaPanel>) -> impl IntoElement + use<> {
    let (mark, name) = match &usage.place {
        Place::Operation(key) => (
            MethodLabel::new(key.method.to_string()).into_any_element(),
            clip(&key.path),
        ),
        Place::Schema(name) => (icon(Icon::Braces).into_any_element(), clip(name)),
        Place::Elsewhere(name) => (icon(Icon::File).into_any_element(), clip(name)),
    };
    let detail = clip(&usage.detail);
    let opened = usage.clone();
    div().mx(px(-12.)).child(
        Row::tree(("usage", index), 0)
            .accessible_label(format!("Open {name}, {detail}"))
            .child(div().w(px(4.)).mr(px(-8.)))
            .child(mark)
            .child(code(name).truncate())
            .child(code(detail).truncate().color(cx.colors().muted))
            .on_click(cx.listener(move |panel, _, _, cx| panel.open_usage(&opened, cx))),
    )
}
