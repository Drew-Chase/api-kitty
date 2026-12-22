use std::time::Duration;

use gpui_kit::{Entity, TestAppContext, VisualTestContext};
use kitten_spec::Severity;

use super::ProblemsPanel;
use crate::screens::problems::model::Show;
use crate::state::View;
use crate::support::{SPEC, TestApp, wait_until};

fn errors_of(panel: &ProblemsPanel) -> Vec<usize> {
    let problems = panel.problems.iter().enumerate();
    let errors = problems.filter(|(_, problem)| problem.severity == Severity::Error);
    errors.map(|(index, _)| index).collect()
}

fn wait_for_errors(panel: &Entity<ProblemsPanel>, wanted: usize, cx: &mut VisualTestContext) {
    let executor = cx.executor();
    wait_until(cx, |cx| {
        executor.advance_clock(Duration::from_millis(200));
        cx.run_until_parked();
        panel.read_with(cx, |panel, _| errors_of(panel).len() == wanted)
    });
}

#[gpui_kit::test]
fn problems_are_listed_filtered_opened_and_fixed(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let broken = SPEC.replacen("schemas/Cat'", "schemas/Cot'", 1);
    let document = app.open_text(&broken, cx);
    let state = app.state.clone();
    let (panel, cx) = cx.add_window_view(|window, cx| ProblemsPanel::new(state, window, cx));
    wait_for_errors(&panel, 1, cx);

    panel.update(cx, |panel, cx| panel.choose(&1, cx));
    let error = panel.read_with(cx, |panel, _| {
        assert_eq!(panel.show, Show::Errors);
        assert_eq!(panel.shown, errors_of(panel));
        panel.shown[0]
    });
    panel.update(cx, |panel, cx| panel.open(0, cx));
    cx.run_until_parked();
    let view = app.state.workspace.read_with(cx, |workspace, _| workspace.view());
    assert_eq!(view, View::Source);

    panel.update(cx, |panel, cx| panel.fix(error, cx));
    wait_for_errors(&panel, 0, cx);
    assert!(document.read_with(cx, |document, _| document.spec().text() == SPEC));
}
