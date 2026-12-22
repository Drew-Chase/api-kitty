use std::sync::Arc;

use kitten_contract::Check;
use kitten_spec::Operation;
use kitten_ui::text_view::TextDocument;

use super::wording;
use crate::response::{Answer, ResponseBody};

const LONGEST_DESCRIPTION: usize = 200;
const LONGEST_REASON: usize = 60;

pub(super) struct AnswerSummary {
    answer: Arc<Answer>,
    pub reason: String,
    pub duration: String,
    pub size: String,
    pub spec_line: Option<SpecLine>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SpecLine {
    pub text: String,
    pub is_described: bool,
}

impl AnswerSummary {
    pub fn new(answer: Arc<Answer>, description: Option<String>) -> Self {
        let response = &answer.response;
        Self {
            reason: wording::clip(&response.reason, LONGEST_REASON),
            duration: wording::duration(response.elapsed),
            size: wording::size(response.body.len()),
            spec_line: spec_line(&answer, description),
            answer,
        }
    }

    pub fn answer(&self) -> &Arc<Answer> {
        &self.answer
    }

    pub fn status(&self) -> u16 {
        self.answer.response.status
    }

    pub fn body_text(&self) -> Option<Arc<TextDocument>> {
        match &self.answer.body {
            ResponseBody::Text(document) => Some(Arc::clone(document)),
            ResponseBody::Empty | ResponseBody::Binary => None,
        }
    }

    pub fn headers_text(&self) -> String {
        let headers = self.answer.response.headers.iter();
        let lines: Vec<String> = headers.map(|(name, value)| format!("{name}: {value}")).collect();
        lines.join("\n")
    }

    pub fn header_count(&self) -> usize {
        self.answer.response.headers.len()
    }

    pub fn checks(&self) -> &[Check] {
        self.answer.report.as_ref().map_or(&[], |report| &report.checks)
    }

    pub fn is_truncated(&self) -> bool {
        self.answer.response.truncated
    }

    pub fn can_save_example(&self) -> bool {
        (200..300).contains(&self.status()) && self.body_text().is_some()
    }
}

fn spec_line(answer: &Answer, description: Option<String>) -> Option<SpecLine> {
    let status = answer.response.status;
    let Some(report) = &answer.report else {
        return Some(SpecLine {
            text: "This operation is no longer in the spec, so the response wasn't checked.".to_owned(),
            is_described: false,
        });
    };
    if !report.described {
        return Some(SpecLine {
            text: format!("The spec doesn't describe a {status} response for this operation."),
            is_described: false,
        });
    }
    (status >= 400).then(|| SpecLine {
        text: match description.filter(|description| !description.trim().is_empty()) {
            Some(description) => format!(
                "Described in the spec: \u{201c}{}\u{201d}",
                wording::clip(description.trim(), LONGEST_DESCRIPTION)
            ),
            None => "Described in the spec.".to_owned(),
        },
        is_described: true,
    })
}

pub(super) fn description_of(operation: &Operation, status: u16) -> Option<String> {
    let exact = status.to_string();
    let range = format!("{}XX", status / 100);
    let find = |wanted: &str| {
        let mut responses = operation.responses.iter();
        responses.find(|response| response.status.eq_ignore_ascii_case(wanted))
    };
    let found = find(&exact).or_else(|| find(&range)).or_else(|| find("default"));
    found.map(|response| response.description.clone())
}

#[cfg(test)]
#[path = "../../../tests/screens/response/answer.rs"]
mod tests;
