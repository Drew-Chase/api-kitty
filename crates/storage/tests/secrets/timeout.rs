use super::*;

#[test]
fn returns_the_result_of_a_quick_task() {
    assert_eq!(run_within(Duration::from_secs(5), || 7), Some(7));
}

#[test]
fn gives_up_on_a_stuck_task() {
    let (release, blocked) = mpsc::channel::<()>();

    let result = run_within(Duration::from_millis(20), move || blocked.recv().is_ok());

    assert_eq!(result, None);
    drop(release);
}
