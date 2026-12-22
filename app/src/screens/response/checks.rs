use gpui_kit::{App, Hsla, IntoElement, ParentElement, Styled, div, px};
use kitten_contract::{Check, CheckOutcome};
use kitten_ui::prelude::*;
use kitten_ui::scroll;

use super::wording::clip;

const MOST_DETAILS: usize = 100;
const LONGEST_DETAIL: usize = 500;

pub(super) fn list(checks: &[Check], cx: &App) -> impl IntoElement {
    let rows = checks.iter().map(|check| row(check, cx));
    let content = column().gap(px(0.)).children(rows);
    let content = match checks.is_empty() {
        true => content.child(
            div()
                .p(px(12.))
                .child(code("There is nothing to check this response against.").wrap()),
        ),
        false => content,
    };
    scroll::vertical("checks").size_full().child(content)
}

fn row(check: &Check, cx: &App) -> impl IntoElement {
    let (glyph, color, word) = look(check.outcome, cx.colors());
    let muted = cx.colors().muted;
    let details = details_of(check)
        .into_iter()
        .map(|detail| note(detail).wrap().color(muted));
    div()
        .flex()
        .gap(px(10.))
        .px(px(12.))
        .py(px(8.))
        .line_below(cx)
        .child(div().flex_none().pt(px(2.)).child(icon(glyph).color(color)))
        .child(
            column()
                .flex_1()
                .gap(px(2.))
                .child(code(clip(&check.title, LONGEST_DETAIL)).wrap())
                .children(details),
        )
        .child(note(word).color(color))
}

pub(super) fn details_of(check: &Check) -> Vec<String> {
    let mut details: Vec<String> = check
        .details
        .iter()
        .take(MOST_DETAILS)
        .map(|detail| clip(detail, LONGEST_DETAIL))
        .collect();
    let hidden = check.details.len().saturating_sub(MOST_DETAILS);
    if hidden > 0 {
        details.push(format!("And {hidden} more."));
    }
    details
}

fn look(outcome: CheckOutcome, colors: &Colors) -> (Icon, Hsla, &'static str) {
    match outcome {
        CheckOutcome::Passed => (Icon::Check, colors.ok, "Passed"),
        CheckOutcome::Failed => (Icon::Error, colors.server, "Failed"),
        CheckOutcome::Skipped => (Icon::Warn, colors.muted, "Skipped"),
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/response/checks.rs"]
mod tests;
