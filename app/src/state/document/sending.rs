use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{AppContext, AsyncApp, Context, Task, WeakEntity};
use kitten_http::{HttpClient, HttpError, HttpRequest, HttpResponse, RequestOptions, Secret};
use kitten_spec::Operation;
use kitten_storage::{HistoryEntry, Timestamp, Uuid};

use super::OpenDocument;
use crate::request::{
    ActiveServer, BuildError, CredentialSlot, Redactor, RequestDraft, RequestPlan, SentRequest, ServerSelection,
    auth_entries, credential_slots, required_schemes, secret_values, server_scope,
};
use crate::response::{Answer, FailureKind, SendFailure};
use crate::state::{Exchange, OperationKey, RequestSession, Snapshot};

const CANCELLED: &str = "The request was cancelled.";

type Credentials = Result<HashMap<CredentialSlot, Secret>, String>;

struct Attempt {
    session: WeakEntity<RequestSession>,
    snapshot: Arc<Snapshot>,
    operation: Operation,
    draft: RequestDraft,
    server: Option<ActiveServer>,
    selection: ServerSelection,
    options: RequestOptions,
    credentials: Task<Credentials>,
    known_credentials: HashMap<CredentialSlot, Secret>,
    http: Arc<HttpClient>,
}

struct Prepared {
    request: HttpRequest,
    redactor: Redactor,
    record: SentRecord,
}

#[derive(Clone)]
struct SentRecord {
    entry: HistoryEntry,
    sent: SentRequest,
    exact: RequestDraft,
}

pub(super) struct InFlight {
    record: SentRecord,
    started_at: Instant,
}

impl OpenDocument {
    pub fn send(&mut self, key: &OperationKey, cx: &mut Context<Self>) {
        let session = self.session(key, cx);
        if session.read(cx).is_sending() {
            return;
        }
        if session.read(cx).draft().is_none() {
            session.update(cx, |session, _| session.sends_when_ready = true);
            return;
        }
        let settled = self.settle(cx);
        let sender = session.downgrade();
        let running = cx.spawn(async move |document, cx| {
            settled.await;
            let attempt = document.update(cx, |document, cx| document.start_attempt(&sender, cx));
            match attempt {
                Ok(Some(attempt)) => run(attempt, &document, cx).await,
                _ => {
                    let gone = SendFailure::not_sent("This operation is no longer in the spec.");
                    finish(&sender, Exchange::Failed(gone), cx);
                }
            }
        });
        let started_at = cx.background_executor().now();
        session.update(cx, |session, cx| session.begin(started_at, running, cx));
    }

    pub fn cancel(&mut self, key: &OperationKey, cx: &mut Context<Self>) {
        let Some(session) = self.sessions.get(key).cloned() else {
            return;
        };
        if !session.read(cx).is_sending() {
            return;
        }
        let failure = SendFailure {
            kind: FailureKind::Cancelled,
            message: CANCELLED.to_owned(),
        };
        session.update(cx, |session, cx| session.stop(failure, cx));
        if let Some(in_flight) = self.in_flight.remove(&session.entity_id()) {
            let elapsed = cx.background_executor().now() - in_flight.started_at;
            self.record(in_flight.record, None, Some(CANCELLED.to_owned()), elapsed, cx);
        }
    }

    fn start_attempt(&mut self, session: &WeakEntity<RequestSession>, cx: &mut Context<Self>) -> Option<Attempt> {
        let entity = session.upgrade()?;
        let (key, draft) = {
            let session = entity.read(cx);
            (session.key().clone(), session.draft()?.clone())
        };
        let operation = self.outline().operation(&key)?.clone();
        let server = self.active_server();
        let slots = self.slots_for(&operation, &draft, server.as_ref());
        Some(Attempt {
            session: session.clone(),
            snapshot: Arc::clone(&self.snapshot),
            operation,
            draft,
            server,
            selection: self.server.clone(),
            options: self.settings.read(cx).request_options(),
            credentials: self.vault.update(cx, |vault, cx| vault.fetch(slots, cx)),
            known_credentials: self.vault.read(cx).credentials().clone(),
            http: Arc::clone(&self.services.http),
        })
    }

    pub fn needed_credentials(&self, key: &OperationKey, security_choice: usize) -> Vec<CredentialSlot> {
        let Some(operation) = self.outline().operation(key) else {
            return Vec::new();
        };
        let scope = self.active_server().map(|server| server.secret_scope());
        let schemes = required_schemes(operation, &self.outline().security_schemes, security_choice);
        let schemes = schemes.into_iter();
        schemes
            .flat_map(|scheme| credential_slots(scheme, scope.as_deref().unwrap_or_default()))
            .collect()
    }

    fn slots_for(
        &self,
        operation: &Operation,
        draft: &RequestDraft,
        server: Option<&ActiveServer>,
    ) -> Vec<CredentialSlot> {
        match server {
            Some(_) => self.needed_credentials(&OperationKey::of(operation), draft.security_choice),
            None => Vec::new(),
        }
    }

    fn record(
        &mut self,
        record: SentRecord,
        status: Option<u16>,
        error: Option<String>,
        elapsed: Duration,
        cx: &mut Context<Self>,
    ) {
        let entry = HistoryEntry {
            status,
            error,
            elapsed_ms: u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
            ..record.entry
        };
        self.add_history(entry, record.sent, record.exact, cx);
    }
}

async fn run(attempt: Attempt, document: &WeakEntity<OpenDocument>, cx: &mut AsyncApp) {
    let session = attempt.session.clone();
    let http = Arc::clone(&attempt.http);
    let snapshot = Arc::clone(&attempt.snapshot);
    let key = OperationKey::of(&attempt.operation);
    let prepared = prepare(attempt, cx).await;
    let Prepared {
        request,
        redactor,
        record,
    } = match prepared {
        Ok(prepared) => prepared,
        Err(failure) => return finish(&session, Exchange::Failed(failure), cx),
    };
    let started_at = cx.background_executor().now();
    let in_flight = InFlight {
        record: record.clone(),
        started_at,
    };
    let session_id = session.entity_id();
    let _ = document.update(cx, |document, _| document.in_flight.insert(session_id, in_flight));
    let outcome = http.send(request).await;
    let elapsed = cx.background_executor().now() - started_at;
    let received = cx.background_spawn(async move { read_outcome(outcome, elapsed, &snapshot, &key, redactor) });
    let received = received.await;
    finish(&session, received.exchange, cx);
    let _ = document.update(cx, |document, cx| {
        document.in_flight.remove(&session_id);
        if received.was_sent {
            document.record(record, received.status, received.error, received.elapsed, cx);
        }
    });
}

async fn prepare(attempt: Attempt, cx: &mut AsyncApp) -> Result<Prepared, SendFailure> {
    let Attempt {
        snapshot,
        operation,
        draft,
        server,
        selection,
        options,
        credentials,
        mut known_credentials,
        ..
    } = attempt;
    let credentials = credentials.await.map_err(SendFailure::not_sent)?;
    known_credentials.extend(credentials.clone());
    let building = cx.background_spawn(async move {
        let scope = server.as_ref().map(ActiveServer::secret_scope).unwrap_or_default();
        let schemes = required_schemes(&operation, &snapshot.outline.security_schemes, draft.security_choice);
        let plan = RequestPlan {
            auth: auth_entries(&schemes, &scope, &credentials),
            address: server.map(|server| server.address),
            snapshot: Arc::clone(&snapshot),
            operation,
            draft,
            options,
        };
        let redactor = Redactor::new(&secret_values(&known_credentials)).and_auth(&plan.auth);
        let request = plan.build().map_err(|error| not_sent(&error, &redactor))?;
        let record = sent_record(&plan, selection, &redactor);
        Ok(Prepared {
            request,
            redactor,
            record,
        })
    });
    building.await
}

fn not_sent(error: &BuildError, redactor: &Redactor) -> SendFailure {
    SendFailure::not_sent(redactor.hide(&error.to_string()))
}

fn sent_record(plan: &RequestPlan, selection: ServerSelection, redactor: &Redactor) -> SentRecord {
    let id = Uuid::new_v4();
    let redacted = redactor.draft(&plan.draft);
    let address = plan.address.as_deref().unwrap_or_default();
    SentRecord {
        entry: HistoryEntry {
            id,
            sent_at: Timestamp::now(),
            method: plan.operation.method.to_string(),
            path: redactor.path(&plan.snapshot.document, &plan.operation, &plan.draft),
            server: redactor.hide(&server_scope(address)),
            status: None,
            error: None,
            elapsed_ms: 0,
        },
        sent: SentRequest {
            id,
            operation: OperationKey::of(&plan.operation).to_string(),
            server: selection,
            draft: redacted.draft,
            hides_values: redacted.hides_values,
        },
        exact: plan.draft.clone(),
    }
}

struct Received {
    exchange: Exchange,
    was_sent: bool,
    status: Option<u16>,
    error: Option<String>,
    elapsed: Duration,
}

fn read_outcome(
    outcome: Result<HttpResponse, HttpError>,
    elapsed: Duration,
    snapshot: &Snapshot,
    key: &OperationKey,
    redactor: Redactor,
) -> Received {
    match outcome {
        Ok(response) => Received {
            was_sent: true,
            status: Some(response.status),
            error: None,
            elapsed: response.elapsed,
            exchange: Exchange::Answered(Arc::new(Answer::read(snapshot, key, response, redactor))),
        },
        Err(error) => {
            let failure = SendFailure::of(&error, &redactor);
            Received {
                was_sent: failure.kind != FailureKind::NotSent,
                status: None,
                error: Some(failure.message.clone()),
                elapsed,
                exchange: Exchange::Failed(failure),
            }
        }
    }
}

fn finish(session: &WeakEntity<RequestSession>, exchange: Exchange, cx: &mut AsyncApp) {
    let _ = session.update(cx, |session, cx| session.finish(exchange, cx));
}

#[cfg(test)]
#[path = "../../../tests/state/document/sending.rs"]
mod tests;
