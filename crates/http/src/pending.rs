use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use tokio::sync::oneshot;
use tokio_util::sync::{CancellationToken, DropGuard};

use crate::{HttpError, HttpResponse};

pub(crate) type Outcome = Result<HttpResponse, HttpError>;

pub struct PendingRequest {
    outcome: oneshot::Receiver<Outcome>,
    token: CancellationToken,
    _cancel_on_drop: DropGuard,
}

impl PendingRequest {
    pub(crate) fn new(outcome: oneshot::Receiver<Outcome>, token: CancellationToken) -> Self {
        Self {
            outcome,
            _cancel_on_drop: token.clone().drop_guard(),
            token,
        }
    }

    pub fn cancel_handle(&self) -> CancelHandle {
        CancelHandle(self.token.clone())
    }
}

impl Future for PendingRequest {
    type Output = Result<HttpResponse, HttpError>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        Pin::new(&mut self.outcome)
            .poll(context)
            .map(|received| received.unwrap_or(Err(HttpError::Cancelled)))
    }
}

#[derive(Clone, Debug)]
pub struct CancelHandle(CancellationToken);

impl CancelHandle {
    pub fn cancel(&self) {
        self.0.cancel();
    }
}

#[cfg(test)]
#[path = "../tests/pending.rs"]
mod tests;
