use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{AppContext, Context};
use kitten_spec::{Problem, Severity};

use super::{DocumentEvent, OpenDocument};

const CHECK_DELAY: Duration = Duration::from_millis(150);

impl OpenDocument {
    pub fn problems(&self) -> &Arc<[Problem]> {
        &self.problems
    }

    pub fn problem_count(&self, severity: Severity) -> usize {
        let of_severity = self.problems.iter().filter(|problem| problem.severity == severity);
        of_severity.count()
    }

    pub fn is_checking_problems(&self) -> bool {
        self.problems_revision != Some(self.snapshot.revision)
    }

    pub(super) fn check_problems(&mut self, cx: &mut Context<Self>) {
        let delay = cx.background_executor().timer(CHECK_DELAY);
        let snapshot = Arc::clone(&self.snapshot);
        self.problems_task = Some(cx.spawn(async move |document, cx| {
            delay.await;
            let revision = snapshot.revision;
            let checking = cx.background_spawn(async move { snapshot.document.problems() });
            let problems = checking.await;
            let _ = document.update(cx, |document, cx| {
                if document.snapshot.revision == revision {
                    document.problems = problems.into();
                    document.problems_revision = Some(revision);
                    document.announce(DocumentEvent::ProblemsChanged, cx);
                }
            });
        }));
    }
}

#[cfg(test)]
#[path = "../../../tests/state/document/problems.rs"]
mod tests;
