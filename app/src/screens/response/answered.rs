use gpui_kit::{
    AnyElement, ClipboardItem, Context, IntoElement, ParentElement, Styled, div, prelude::FluentBuilder, px,
};
use kitten_ui::prelude::*;
use kitten_ui::status::status_color;

use super::answer::{AnswerSummary, SpecLine};
use super::{Part, ResponsePanel, checks};
use crate::response::ResponseBody;

const TRUNCATED_SAVE: &str = "The response was cut short, so it can't be saved as an example";

impl ResponsePanel {
    pub(super) fn render_answer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(summary) = &self.answer else {
            return div();
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .child(self.status_bar(summary, cx))
            .children(summary.spec_line.as_ref().map(|line| spec_band(summary, line, cx)))
            .child(self.part_tabs(summary, cx))
            .child(div().flex_1().min_h_0().child(self.part_content(summary, cx)))
    }

    fn status_bar(&self, summary: &AnswerSummary, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.colors().muted;
        line()
            .flex_none()
            .flex_wrap()
            .px(px(10.))
            .py(px(8.))
            .line_below(cx)
            .child(
                StatusLabel::new(summary.status())
                    .reason(summary.reason.clone())
                    .large(),
            )
            .child(note(summary.duration.clone()).color(muted))
            .child(note(summary.size.clone()).color(muted))
            .child(spacer())
            .when(summary.can_save_example(), |bar| {
                bar.child(self.save_button(summary, cx))
            })
            .child(
                IconButton::new("copy-body", Icon::Copy, "Copy response body")
                    .disabled(summary.body_text().is_none())
                    .on_click(cx.listener(|panel, _, _, cx| panel.copy_body(cx))),
            )
    }

    fn save_button(&self, summary: &AnswerSummary, cx: &mut Context<Self>) -> Button {
        let button = Button::new("save-example", "Save as example")
            .icon(Icon::Save)
            .disabled(summary.is_truncated())
            .on_click(cx.listener(|panel, _, window, cx| panel.open_save_example(window, cx)));
        match summary.is_truncated() {
            true => button.tooltip(TRUNCATED_SAVE),
            false => button,
        }
    }

    pub(super) fn copy_body(&self, cx: &mut Context<Self>) {
        let text = self.answer.as_ref().and_then(AnswerSummary::body_text);
        if let Some(document) = text {
            cx.write_to_clipboard(ClipboardItem::new_string(document.text().to_string()));
        }
    }

    fn part_tabs(&self, summary: &AnswerSummary, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = Part::ALL.iter().position(|part| *part == self.part).unwrap_or_default();
        Tabs::new("response-parts", selected)
            .tab("Body")
            .tab(Tab::new("Headers").count(summary.header_count()))
            .tab(Tab::new("Checks").count(summary.checks().len()))
            .on_select(cx.listener(|panel, index: &usize, _, cx| {
                panel.part = Part::ALL.get(*index).copied().unwrap_or_default();
                cx.notify();
            }))
    }

    fn part_content(&self, summary: &AnswerSummary, cx: &mut Context<Self>) -> AnyElement {
        match self.part {
            Part::Body => self.body_part(summary, cx),
            Part::Headers => self.headers.clone().into_any_element(),
            Part::Checks => checks::list(summary.checks(), cx).into_any_element(),
        }
    }

    fn body_part(&self, summary: &AnswerSummary, cx: &mut Context<Self>) -> AnyElement {
        let content = match &summary.answer().body {
            ResponseBody::Text(_) => self.body.clone().into_any_element(),
            ResponseBody::Empty => EmptyState::plain()
                .message("The response has no body.")
                .into_any_element(),
            ResponseBody::Binary => EmptyState::plain()
                .message(format!(
                    "The body isn't text, so it can't be shown. It is {}.",
                    summary.size
                ))
                .into_any_element(),
        };
        if !summary.is_truncated() {
            return content;
        }
        let warning = format!(
            "Only the first {} was downloaded, because the body is larger than the limit in settings.",
            summary.size
        );
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .child(
                div()
                    .flex_none()
                    .p(px(8.))
                    .line_below(cx)
                    .child(Notice::new(Icon::Warn, warning)),
            )
            .child(div().flex_1().min_h_0().child(content))
            .into_any_element()
    }
}

fn spec_band(summary: &AnswerSummary, line_of_text: &SpecLine, cx: &Context<ResponsePanel>) -> impl IntoElement {
    let warning_color = status_color(&summary.status().to_string(), cx.colors());
    line()
        .relative()
        .flex_none()
        .gap(px(12.))
        .px(px(12.))
        .py(px(8.))
        .line_below(cx)
        .when(!line_of_text.is_described, |band| {
            band.child(div().absolute().left_0().top_0().bottom_0().w(px(4.)).bg(warning_color))
        })
        .child(mascot(Mascot::for_status(summary.status())).scale(2))
        .child(div().flex_1().min_w_0().child(code(line_of_text.text.clone()).wrap()))
}
