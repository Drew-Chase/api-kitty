use super::{FilledRange, RUNNER_SHARE, STEPS};

#[test]
fn the_runner_starts_partly_hidden_and_moves_right() {
    let first = FilledRange::at_step(0);
    assert!(first.start < 0.);
    assert!(first.end > 0.);
    for step in 1..STEPS {
        assert!(FilledRange::at_step(step).start > FilledRange::at_step(step - 1).start);
    }
}

#[test]
fn the_runner_keeps_its_length() {
    for step in 0..STEPS {
        let range = FilledRange::at_step(step);
        assert!((range.end - range.start - RUNNER_SHARE).abs() < 0.001);
    }
}
