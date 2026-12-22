use futures::executor::block_on;

use super::*;

#[test]
fn a_lost_task_reads_as_cancelled() {
    let (sender, receiver) = oneshot::channel();
    let pending = PendingRequest::new(receiver, CancellationToken::new());

    drop(sender);

    assert_eq!(block_on(pending).unwrap_err(), HttpError::Cancelled);
}

#[test]
fn dropping_cancels_the_token() {
    let (_sender, receiver) = oneshot::channel();
    let token = CancellationToken::new();

    drop(PendingRequest::new(receiver, token.clone()));

    assert!(token.is_cancelled());
}
