use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{App, AppContext, Context, Entity, Global, Subscription, Task, WeakEntity};

use super::edit::schema_pointer;
use super::model::usage::Usage;
use crate::state::{AppState, DocumentEvent, OpenDocument, Snapshot, WorkspaceEvent};

const DELAY: Duration = Duration::from_millis(200);

#[derive(Default)]
struct Shared(WeakSlot);

type WeakSlot = Option<WeakEntity<SchemaUsages>>;

impl Global for Shared {}

pub struct SchemaUsages {
    state: AppState,
    document: Option<Entity<OpenDocument>>,
    schema: Option<String>,
    found: Option<Arc<[Usage]>>,
    counts: Option<HashMap<String, usize>>,
    search: Option<Task<()>>,
    document_events: Option<Subscription>,
    _workspace_events: Subscription,
}

impl SchemaUsages {
    pub fn shared(state: &AppState, cx: &mut App) -> Entity<Self> {
        let known = cx.default_global::<Shared>().0.as_ref().and_then(WeakEntity::upgrade);
        known.unwrap_or_else(|| {
            let usages = cx.new(|cx| Self::new(state.clone(), cx));
            cx.set_global(Shared(Some(usages.downgrade())));
            usages
        })
    }

    fn new(state: AppState, cx: &mut Context<Self>) -> Self {
        let workspace_events = cx.subscribe(&state.workspace, |usages, _, event, cx| {
            if matches!(event, WorkspaceEvent::ActiveDocumentChanged) {
                usages.follow_document(cx);
            }
        });
        let mut usages = Self {
            state,
            document: None,
            schema: None,
            found: None,
            counts: None,
            search: None,
            document_events: None,
            _workspace_events: workspace_events,
        };
        usages.follow_document(cx);
        usages
    }

    pub fn of(&self, schema: &str) -> Option<&Arc<[Usage]>> {
        self.found.as_ref().filter(|_| self.schema.as_deref() == Some(schema))
    }

    pub fn count(&self, schema: &str) -> Option<usize> {
        let counts = self.counts.as_ref()?;
        Some(counts.get(schema).copied().unwrap_or(0))
    }

    fn follow_document(&mut self, cx: &mut Context<Self>) {
        self.document = self.state.active_document(cx);
        self.counts = None;
        self.document_events = self.document.as_ref().map(|document| {
            cx.subscribe(document, |usages, _, event, cx| match event {
                DocumentEvent::SchemaSelected => usages.start_over(cx),
                DocumentEvent::Changed(_) => usages.search(DELAY, cx),
                _ => {}
            })
        });
        self.start_over(cx);
    }

    fn start_over(&mut self, cx: &mut Context<Self>) {
        self.found = None;
        self.search(Duration::ZERO, cx);
        cx.notify();
    }

    fn search(&mut self, delay: Duration, cx: &mut Context<Self>) {
        let document = self.document.as_ref().map(|document| document.read(cx));
        self.schema = document.and_then(|document| document.selected_schema().map(str::to_owned));
        let schema = self.schema.clone();
        let Some(document) = document else {
            self.search = None;
            return;
        };
        let snapshot = Arc::clone(document.snapshot());
        let timer = cx.background_executor().timer(delay);
        self.search = Some(cx.spawn(async move |usages, cx| {
            if !delay.is_zero() {
                timer.await;
            }
            let search = cx.background_spawn(async move {
                let found = schema.map(|schema| find_usages(&snapshot, &schema));
                (found, snapshot.document.schema_uses())
            });
            let (found, counts) = search.await;
            let _ = usages.update(cx, |usages, cx| {
                usages.found = found;
                usages.counts = Some(counts);
                cx.notify();
            });
        }));
    }
}

fn find_usages(snapshot: &Snapshot, schema: &str) -> Arc<[Usage]> {
    let target = schema_pointer(schema);
    let usages = snapshot.document.usages_of(&target).into_iter();
    let from_elsewhere = usages.filter(|usage| !usage.starts_with(&target));
    from_elsewhere.map(Usage::at).collect()
}

#[cfg(test)]
#[path = "../../../tests/screens/schema_editor/usages.rs"]
mod tests;
