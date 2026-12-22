use gpui_kit::TestAppContext;

use super::Worker;

#[gpui_kit::test]
async fn jobs_run_in_order_and_answer(cx: &mut TestAppContext) {
    let worker = Worker::new(Vec::new(), &cx.executor());
    for number in 0..5 {
        worker.run(move |numbers| numbers.push(number));
    }
    let numbers = worker.run(|numbers| numbers.clone()).wait().await;
    assert_eq!(numbers, Some(vec![0, 1, 2, 3, 4]));
}

#[gpui_kit::test]
fn queued_jobs_still_run_after_the_worker_is_dropped(cx: &mut TestAppContext) {
    let (sender, receiver) = std::sync::mpsc::channel();
    let worker = Worker::new((), &cx.executor());
    worker.run(move |()| sender.send(1));
    drop(worker);
    cx.run_until_parked();
    assert_eq!(receiver.try_recv(), Ok(1));
}
