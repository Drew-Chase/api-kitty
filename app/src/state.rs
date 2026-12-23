mod appearance;
mod document;
mod import;
mod session;
mod settings;
mod snapshot;
mod updates;
mod vault;
mod workspace;

use std::rc::Rc;

use gpui_kit::{App, AppContext, Entity, Global};
use kitten_storage::{Settings, WindowPlacement};

use crate::file_picker::FilePicker;
use crate::services::Services;

pub use document::{
    ChangeKind, ChangeOrigin, ChangedPlace, DiskState, DocumentEvent, EditError, OpenDocument, Resend, SaveOutcome,
    UnsavedChange,
};
pub use import::{Import, ImportResult, ImportSource, ImportStep, OpenedSpec, Placement, Search};
pub use session::{Exchange, RequestSession, SessionEvent};
pub use settings::{AppSettings, SettingsEvent};
pub use snapshot::{OperationKey, Outline, Snapshot};
pub use updates::{UpdateStep, Updates, UpdatesEvent};
pub use vault::{Vault, VaultEvent};
pub use workspace::{Notice, NoticeKind, RecentSpec, View, Workspace, WorkspaceEvent};

#[derive(Clone)]
pub struct AppState {
    pub workspace: Entity<Workspace>,
    pub settings: Entity<AppSettings>,
    pub updates: Entity<Updates>,
}

impl Global for AppState {}

impl AppState {
    pub fn start(services: Services, settings: Settings, picker: Rc<dyn FilePicker>, cx: &mut App) -> Self {
        let settings = cx.new(|cx| AppSettings::new(services.clone(), settings, cx));
        let workspace = cx.new(|cx| Workspace::new(services, settings.clone(), picker, cx));
        let updates = cx.new(|cx| Updates::new(workspace.clone(), cx));
        let state = Self {
            workspace,
            settings,
            updates,
        };
        cx.set_global(state.clone());
        state
    }

    pub fn global(cx: &App) -> &Self {
        cx.global::<Self>()
    }

    pub(crate) fn services<'a>(&self, cx: &'a App) -> &'a Services {
        self.workspace.read(cx).services()
    }

    pub(crate) fn save_window(&self, window: WindowPlacement, cx: &App) -> impl Future<Output = ()> + use<> {
        let saving = self.services(cx).files.run(move |storage| storage.save_window(&window));
        async move {
            if let Some(Err(error)) = saving.wait().await {
                tracing::warn!(%error, "the window's size and position were not saved");
            }
        }
    }

    pub fn new_import(&self, cx: &mut App) -> Entity<Import> {
        let services = self.services(cx).clone();
        let workspace = self.workspace.clone();
        cx.new(|cx| Import::new(workspace, services, cx))
    }

    pub fn request_quit(&self, cx: &mut App) {
        self.updates.update(cx, |updates, _| updates.cancel_restart());
        self.workspace.update(cx, Workspace::request_quit);
    }

    pub fn active_document(&self, cx: &App) -> Option<Entity<OpenDocument>> {
        self.workspace.read(cx).active_document().cloned()
    }
}
