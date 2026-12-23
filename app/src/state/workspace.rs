mod closing;
mod layouts;
mod opening;
mod recent;

use std::rc::Rc;

use gpui_kit::{AppContext, Context, Entity, EntityId, EventEmitter, Subscription, Task};

use super::document::LocalData;
use super::{AppSettings, DocumentEvent, OpenDocument, SaveOutcome, SettingsEvent, Snapshot};
use crate::file_picker::{FilePicker, suggested_file_name};
use crate::services::Services;

pub use recent::RecentSpec;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum View {
    #[default]
    Send,
    Endpoints,
    Schemas,
    Source,
    Servers,
}

impl View {
    pub const ALL: [Self; 5] = [Self::Send, Self::Endpoints, Self::Schemas, Self::Source, Self::Servers];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeKind {
    Info,
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub kind: NoticeKind,
    pub message: String,
}

#[derive(Clone)]
pub enum WorkspaceEvent {
    DocumentOpened(Entity<OpenDocument>),
    DocumentClosed(EntityId),
    ActiveDocumentChanged,
    OpeningChanged,
    RecentChanged,
    ViewChanged,
    ConfirmClose(Entity<OpenDocument>),
    ConfirmQuit(Vec<Entity<OpenDocument>>),
    SaveConflict(Entity<OpenDocument>),
    Notice(Notice),
}

struct OpenEntry {
    document: Entity<OpenDocument>,
    _events: Subscription,
}

pub struct Workspace {
    services: Services,
    settings: Entity<AppSettings>,
    picker: Rc<dyn FilePicker>,
    documents: Vec<OpenEntry>,
    active: Option<EntityId>,
    opening: usize,
    recent: Vec<RecentSpec>,
    view: View,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<WorkspaceEvent> for Workspace {}

impl Workspace {
    pub(super) fn new(
        services: Services,
        settings: Entity<AppSettings>,
        picker: Rc<dyn FilePicker>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = vec![
            cx.subscribe(&settings, |workspace, _, event, cx| {
                if let SettingsEvent::Failed(message) = event {
                    workspace.notify_error(message.clone(), cx);
                }
            }),
            cx.on_app_quit(Self::finish_writing),
        ];
        let workspace = Self {
            services,
            settings,
            picker,
            documents: Vec::new(),
            active: None,
            opening: 0,
            recent: Vec::new(),
            view: View::default(),
            _subscriptions: subscriptions,
        };
        workspace.refresh_recent(cx);
        workspace
    }

    pub(super) fn services(&self) -> &Services {
        &self.services
    }

    #[cfg(test)]
    pub fn set_other_apps(&mut self, folder: Option<std::path::PathBuf>) {
        self.services.other_apps = folder;
    }

    #[cfg(test)]
    pub fn set_postman_address(&mut self, address: String) {
        self.services.postman_address = Some(address);
    }

    pub fn documents(&self) -> impl Iterator<Item = &Entity<OpenDocument>> {
        self.documents.iter().map(|entry| &entry.document)
    }

    pub fn active_document(&self) -> Option<&Entity<OpenDocument>> {
        let active = self.active?;
        self.documents().find(|document| document.entity_id() == active)
    }

    pub fn activate(&mut self, document: &Entity<OpenDocument>, cx: &mut Context<Self>) {
        self.set_active(Some(document.entity_id()), cx);
    }

    fn set_active(&mut self, active: Option<EntityId>, cx: &mut Context<Self>) {
        if self.active != active {
            self.active = active;
            self.announce(WorkspaceEvent::ActiveDocumentChanged, cx);
        }
    }

    pub fn view(&self) -> View {
        self.view
    }

    pub fn show_view(&mut self, view: View, cx: &mut Context<Self>) {
        if self.view != view {
            self.view = view;
            self.announce(WorkspaceEvent::ViewChanged, cx);
        }
    }

    pub fn save(&mut self, document: &Entity<OpenDocument>, cx: &mut Context<Self>) -> Task<SaveOutcome> {
        let saving = document.update(cx, |document, cx| document.save(cx));
        let document = document.clone();
        cx.spawn(async move |workspace, cx| {
            let outcome = saving.await;
            if outcome != SaveOutcome::NeedsPath {
                return outcome;
            }
            match workspace.update(cx, |workspace, cx| workspace.save_as(&document, cx)) {
                Ok(saving) => saving.await,
                Err(_) => SaveOutcome::Failed,
            }
        })
    }

    pub fn save_as(&mut self, document: &Entity<OpenDocument>, cx: &mut Context<Self>) -> Task<SaveOutcome> {
        let (file_name, format) = {
            let document = document.read(cx);
            let format = document.spec().format();
            let file_name = match document.path() {
                Some(_) => document.file_name(),
                None => suggested_file_name(document.outline().label(), format),
            };
            (file_name, format)
        };
        let choosing = self.picker.choose_save_path(None, &file_name, format);
        let document = document.clone();
        cx.spawn(async move |_, cx| match choosing.await {
            Some(path) => document.update(cx, |document, cx| document.save_as(path, cx)).await,
            None => SaveOutcome::NeedsPath,
        })
    }

    fn add(&mut self, snapshot: Snapshot, local: LocalData, cx: &mut Context<Self>) {
        let (services, settings) = (self.services.clone(), self.settings.clone());
        let document = cx.new(|cx| OpenDocument::new(snapshot, local, services, settings, cx));
        let events = cx.subscribe(&document, Self::on_document_event);
        self.documents.push(OpenEntry {
            document: document.clone(),
            _events: events,
        });
        self.announce(WorkspaceEvent::DocumentOpened(document.clone()), cx);
        self.activate(&document, cx);
        self.remember(&document, cx);
    }

    fn on_document_event(&mut self, document: Entity<OpenDocument>, event: &DocumentEvent, cx: &mut Context<Self>) {
        match event {
            DocumentEvent::Failed(message) => self.notify_error(message.clone(), cx),
            DocumentEvent::SaveConflict => self.announce(WorkspaceEvent::SaveConflict(document), cx),
            DocumentEvent::Saved => {
                let message = format!("Saved {}", document.read(cx).file_name());
                self.notify_info(message, cx);
                self.remember(&document, cx);
            }
            _ => {}
        }
    }

    pub fn notify_info(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.post(NoticeKind::Info, message.into(), cx);
    }

    pub fn notify_error(&mut self, message: impl Into<String>, cx: &mut Context<Self>) {
        self.post(NoticeKind::Error, message.into(), cx);
    }

    fn post(&mut self, kind: NoticeKind, message: String, cx: &mut Context<Self>) {
        cx.emit(WorkspaceEvent::Notice(Notice { kind, message }));
    }

    fn announce(&mut self, event: WorkspaceEvent, cx: &mut Context<Self>) {
        cx.emit(event);
        cx.notify();
    }
}

#[cfg(test)]
#[path = "../../tests/state/workspace.rs"]
mod tests;
