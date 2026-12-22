mod appearance;
mod document;
mod session;
mod settings;
mod snapshot;
mod vault;
mod workspace;

use std::rc::Rc;

use gpui_kit::{App, AppContext, Entity, Global};
use kitten_storage::Settings;

use crate::file_picker::FilePicker;
use crate::services::Services;

pub use document::{
    ChangeKind, ChangeOrigin, ChangedPlace, DiskState, DocumentEvent, EditError, OpenDocument, Resend, SaveOutcome,
    UnsavedChange,
};
pub use session::{Exchange, RequestSession, SessionEvent};
pub use settings::{AppSettings, SettingsEvent};
pub use snapshot::{OperationKey, Outline, Snapshot};
pub use vault::{Vault, VaultEvent};
pub use workspace::{Notice, NoticeKind, RecentSpec, View, Workspace, WorkspaceEvent};

#[derive(Clone)]
pub struct AppState {
    pub workspace: Entity<Workspace>,
    pub settings: Entity<AppSettings>,
}

impl Global for AppState {}

impl AppState {
    pub fn start(services: Services, settings: Settings, picker: Rc<dyn FilePicker>, cx: &mut App) -> Self {
        let settings = cx.new(|cx| AppSettings::new(services.clone(), settings, cx));
        let workspace = cx.new(|cx| Workspace::new(services, settings.clone(), picker, cx));
        let state = Self { workspace, settings };
        cx.set_global(state.clone());
        state
    }

    pub fn global(cx: &App) -> &Self {
        cx.global::<Self>()
    }

    pub fn active_document(&self, cx: &App) -> Option<Entity<OpenDocument>> {
        self.workspace.read(cx).active_document().cloned()
    }
}
