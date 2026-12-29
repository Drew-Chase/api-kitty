mod changes;
mod disk;
mod drafts;
mod editing;
mod examples;
mod head;
mod history;
mod navigation;
mod problems;
mod saving;
mod sending;
mod servers;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_channel::Sender;
use gpui_kit::{AppContext, Context, Entity, EntityId, EventEmitter, Subscription, Task};
use kitten_spec::{Document, Pointer, Problem};
use kitten_storage::{HistoryEntry, SpecKey, Storage, Uuid};

use super::{AppSettings, OperationKey, Outline, RequestSession, Snapshot, Vault, VaultEvent};
use crate::request::{RequestDraft, SavedDrafts, ServerSelection};
use crate::services::Services;
use crate::worker::Worker;

pub use changes::{ChangeKind, ChangedPlace, UnsavedChange};
pub use disk::DiskState;
pub use editing::{ChangeOrigin, EditError};
pub use history::Resend;
pub use saving::SaveOutcome;

use disk::DiskReport;
use editing::{PendingSource, Update};
use head::Head;
use sending::InFlight;

const UNTITLED: &str = "Untitled";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocumentEvent {
    Changed(ChangeOrigin),
    StatusChanged,
    ProblemsChanged,
    ServerChanged,
    ActiveOperationChanged,
    OpenOperationsChanged,
    SchemaSelected,
    HistoryChanged,
    Reveal(Pointer),
    Saved,
    SaveConflict,
    Failed(String),
}

#[derive(Default)]
pub(crate) struct LocalData {
    drafts: SavedDrafts,
    history: Vec<HistoryEntry>,
}

impl LocalData {
    pub fn read(storage: &Storage, spec: &Path) -> Self {
        let key = SpecKey::for_path(spec);
        Self {
            drafts: SavedDrafts::from_value(storage.drafts(&key)),
            history: storage.history(&key),
        }
    }
}

pub struct OpenDocument {
    services: Services,
    settings: Entity<AppSettings>,
    vault: Entity<Vault>,
    worker: Worker<Head>,
    updates: Sender<Update>,
    snapshot: Arc<Snapshot>,
    saved: Arc<Snapshot>,
    local_path: Option<PathBuf>,
    pending_source: Option<PendingSource>,
    source_timer: Option<Task<()>>,
    problems: Arc<[Problem]>,
    problems_revision: Option<u64>,
    problems_task: Option<Task<()>>,
    disk: DiskReport,
    dismissed_disk: Option<DiskReport>,
    _disk_watch: Task<()>,
    sessions: HashMap<OperationKey, Entity<RequestSession>>,
    in_flight: HashMap<EntityId, InFlight>,
    open_operations: Vec<OperationKey>,
    active_operation: Option<OperationKey>,
    selected_schema: Option<String>,
    server: ServerSelection,
    drafts: SavedDrafts,
    drafts_timer: Option<Task<()>>,
    sent_drafts: HashMap<Uuid, RequestDraft>,
    history: Vec<HistoryEntry>,
    subscriptions: Vec<Subscription>,
}

impl EventEmitter<DocumentEvent> for OpenDocument {}

impl OpenDocument {
    pub(crate) fn new(
        snapshot: Snapshot,
        local: LocalData,
        services: Services,
        settings: Entity<AppSettings>,
        cx: &mut Context<Self>,
    ) -> Self {
        let snapshot = Arc::new(snapshot);
        let path = snapshot.document.path().map(Path::to_owned);
        let vault = cx.new(|_| Vault::new(services.clone(), path.clone()));
        let subscriptions = vec![cx.subscribe(&vault, Self::on_vault_event)];
        let mut document = Self {
            worker: Worker::new(Head::new(Arc::clone(&snapshot)), cx.background_executor()),
            updates: Self::listen_for_updates(cx),
            saved: Arc::clone(&snapshot),
            local_path: path,
            pending_source: None,
            source_timer: None,
            problems: Arc::from([]),
            problems_revision: None,
            problems_task: None,
            disk: DiskReport::of(&snapshot),
            dismissed_disk: None,
            _disk_watch: Self::watch_disk(cx),
            sessions: HashMap::new(),
            in_flight: HashMap::new(),
            open_operations: Vec::new(),
            active_operation: None,
            selected_schema: None,
            server: local.drafts.server.clone(),
            drafts: local.drafts,
            drafts_timer: None,
            sent_drafts: HashMap::new(),
            history: local.history,
            subscriptions,
            services,
            settings,
            vault,
            snapshot,
        };
        document.check_problems(cx);
        document
    }

    pub fn spec(&self) -> &Document {
        &self.snapshot.document
    }

    pub fn outline(&self) -> &Outline {
        &self.snapshot.outline
    }

    pub fn snapshot(&self) -> &Arc<Snapshot> {
        &self.snapshot
    }

    pub fn revision(&self) -> u64 {
        self.snapshot.revision
    }

    pub fn path(&self) -> Option<&Path> {
        self.snapshot.document.path()
    }

    pub fn file_name(&self) -> String {
        let title = self.outline().label();
        match self.path().and_then(Path::file_name) {
            Some(name) => name.to_string_lossy().into_owned(),
            None if title.is_empty() => UNTITLED.to_owned(),
            None => title.to_owned(),
        }
    }

    pub fn display_name(&self) -> String {
        self.outline().name.clone().unwrap_or_else(|| self.file_name())
    }

    pub fn is_dirty(&self) -> bool {
        self.snapshot.is_dirty || self.pending_source.is_some() || self.disk.state == DiskState::Missing
    }

    pub fn vault(&self) -> &Entity<Vault> {
        &self.vault
    }

    fn on_vault_event(&mut self, _: Entity<Vault>, event: &VaultEvent, cx: &mut Context<Self>) {
        if let VaultEvent::Failed(message) = event {
            self.fail(message.clone(), cx);
        }
    }

    fn fail(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        cx.emit(DocumentEvent::Failed(message.into()));
    }

    fn announce(&mut self, event: DocumentEvent, cx: &mut Context<Self>) {
        cx.emit(event);
        cx.notify();
    }
}
