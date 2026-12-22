use std::sync::{Arc, OnceLock};

use reqwest::Client;
use reqwest::redirect::Policy;
use tokio::runtime::{Builder, Runtime};
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::exchange::exchange;
use crate::pending::Outcome;
use crate::{HttpError, HttpRequest, PendingRequest};

const WORKER_THREADS: usize = 2;

#[derive(Default)]
struct Connectors {
    verifying: OnceLock<Client>,
    trusting: OnceLock<Client>,
}

impl Connectors {
    fn client(&self, verify_tls: bool) -> Result<Client, HttpError> {
        let slot = if verify_tls { &self.verifying } else { &self.trusting };
        if let Some(client) = slot.get() {
            return Ok(client.clone());
        }
        let client = build_client(verify_tls)?;
        Ok(slot.get_or_init(|| client).clone())
    }
}

fn build_client(verify_tls: bool) -> Result<Client, HttpError> {
    Client::builder()
        .redirect(Policy::none())
        .no_gzip()
        .no_brotli()
        .no_deflate()
        .tls_danger_accept_invalid_certs(!verify_tls)
        .build()
        .map_err(|error| HttpError::Tls(format!("Secure connections can't be set up: {error}.")))
}

pub struct HttpClient {
    runtime: Option<Runtime>,
    connectors: Arc<Connectors>,
}

impl HttpClient {
    pub fn new() -> Result<Self, HttpError> {
        let runtime = Builder::new_multi_thread()
            .worker_threads(WORKER_THREADS)
            .thread_name("kitten-http")
            .enable_all()
            .build()
            .map_err(|error| HttpError::Other(format!("networking could not start ({error})")))?;
        Ok(Self {
            runtime: Some(runtime),
            connectors: Arc::default(),
        })
    }

    pub fn send(&self, request: HttpRequest) -> PendingRequest {
        let (sender, receiver) = oneshot::channel();
        let token = CancellationToken::new();
        if let Some(runtime) = &self.runtime {
            let connectors = Arc::clone(&self.connectors);
            let cancelled = token.clone();
            runtime.spawn(async move {
                let outcome = run(&connectors, request, cancelled).await;
                let _ = sender.send(outcome);
            });
        }
        PendingRequest::new(receiver, token)
    }
}

impl Drop for HttpClient {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

async fn run(connectors: &Connectors, request: HttpRequest, cancelled: CancellationToken) -> Outcome {
    let timeout = request.options.timeout;
    let attempt = async {
        let client = connectors.client(request.options.verify_tls)?;
        tokio::time::timeout(timeout, exchange(&client, request))
            .await
            .unwrap_or(Err(HttpError::TimedOut(timeout)))
    };
    let outcome = tokio::select! {
        biased;
        () = cancelled.cancelled() => Err(HttpError::Cancelled),
        outcome = attempt => outcome,
    };
    if let Err(error) = &outcome {
        tracing::debug!(%error, "request failed");
    }
    outcome
}

#[cfg(test)]
#[path = "../tests/client.rs"]
mod tests;
