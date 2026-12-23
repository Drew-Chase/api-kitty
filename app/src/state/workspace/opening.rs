use std::path::{Path, PathBuf};

use gpui_kit::{App, AppContext, AsyncApp, Context, EntityId, WeakEntity};
use kitten_spec::{Document, Format, SpecError};

use super::{Workspace, WorkspaceEvent};
use crate::file_picker::Choice;
use crate::state::Snapshot;
use crate::state::document::LocalData;

const SAMPLE: &str = include_str!("../../../../examples/whisker-cafe.yaml");

type OpenPaths = Vec<(EntityId, PathBuf)>;

enum Found {
    Open(EntityId),
    Spec(Box<Snapshot>),
}

impl Workspace {
    pub fn open(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let open_paths = self.open_paths(cx);
        let reading = cx.background_spawn(async move { find_or_read(&path, open_paths) });
        self.opening += 1;
        self.announce(WorkspaceEvent::OpeningChanged, cx);
        cx.spawn(async move |workspace, cx| {
            let found = reading.await;
            let _ = show_found(&workspace, found, cx).await;
            let _ = workspace.update(cx, |workspace, cx| {
                workspace.opening -= 1;
                workspace.announce(WorkspaceEvent::OpeningChanged, cx);
            });
        })
        .detach();
    }

    pub fn is_opening(&self) -> bool {
        self.opening > 0
    }

    pub fn choose_file(&self) -> Choice {
        self.picker.choose_file()
    }

    pub fn choose_collection(&self) -> Choice {
        self.picker.choose_collection()
    }

    pub fn choose_folder(&self) -> Choice {
        self.picker.choose_folder()
    }

    pub fn choose_destination(&self) -> Choice {
        self.picker.choose_destination()
    }

    pub fn choose_save_path(&self, path: &Path, format: Format) -> Choice {
        let file_name = path.file_name().unwrap_or_default().to_string_lossy();
        self.picker.choose_save_path(path.parent(), &file_name, format)
    }

    pub fn is_open(&self, path: &Path, cx: &App) -> bool {
        self.documents().any(|document| document.read(cx).path() == Some(path))
    }

    pub(crate) fn add_imported(&mut self, snapshot: Snapshot, cx: &mut Context<Self>) {
        self.add(snapshot, LocalData::default(), cx);
    }

    pub fn choose_and_open(&mut self, cx: &mut Context<Self>) {
        let choosing = self.picker.choose_spec();
        cx.spawn(async move |workspace, cx| {
            if let Some(path) = choosing.await {
                let _ = workspace.update(cx, |workspace, cx| workspace.open(path, cx));
            }
        })
        .detach();
    }

    pub fn create(&mut self, title: &str, format: Format, cx: &mut Context<Self>) {
        let title = title.to_owned();
        self.open_unsaved(move || Ok(Document::new_spec(&title, format)), cx);
    }

    pub fn open_sample(&mut self, cx: &mut Context<Self>) {
        self.open_unsaved(|| Document::parse(SAMPLE, Format::Yaml), cx);
    }

    fn open_unsaved(
        &mut self,
        make: impl FnOnce() -> Result<Document, SpecError> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let making = cx.background_spawn(async move { make().map(|document| Snapshot::new(document, 0)) });
        cx.spawn(async move |workspace, cx| {
            let made = making.await;
            let _ = workspace.update(cx, |workspace, cx| match made {
                Ok(snapshot) => workspace.add(snapshot, LocalData::default(), cx),
                Err(error) => workspace.notify_error(error.to_string(), cx),
            });
        })
        .detach();
    }

    fn open_paths(&self, cx: &Context<Self>) -> OpenPaths {
        self.documents()
            .filter_map(|document| Some((document.entity_id(), document.read(cx).path()?.to_owned())))
            .collect()
    }

    fn find_open(&self, path: &Path, cx: &Context<Self>) -> Option<EntityId> {
        let mut open = self.open_paths(cx).into_iter();
        open.find(|(_, open)| open == path).map(|(id, _)| id)
    }
}

async fn show_found(
    workspace: &WeakEntity<Workspace>,
    found: Result<Found, SpecError>,
    cx: &mut AsyncApp,
) -> gpui_kit::Result<()> {
    let snapshot = match found {
        Ok(Found::Spec(snapshot)) => *snapshot,
        Ok(Found::Open(id)) => return workspace.update(cx, |workspace, cx| workspace.set_active(Some(id), cx)),
        Err(error) => {
            return workspace.update(cx, |workspace, cx| workspace.notify_error(error.to_string(), cx));
        }
    };
    let path = snapshot.document.path().map(Path::to_owned).unwrap_or_default();
    let spec = path.clone();
    let reading = workspace.update(cx, |workspace, _| {
        let files = &workspace.services.files;
        files.run(move |storage| LocalData::read(storage, &spec))
    })?;
    let local = reading.wait().await.unwrap_or_default();
    workspace.update(cx, |workspace, cx| match workspace.find_open(&path, cx) {
        Some(id) => workspace.set_active(Some(id), cx),
        None => workspace.add(snapshot, local, cx),
    })
}

fn find_or_read(path: &Path, open_paths: OpenPaths) -> Result<Found, SpecError> {
    let identity = path.canonicalize().ok();
    let is_same = |open: &Path| identity.is_some() && open.canonicalize().ok() == identity;
    if let Some((id, _)) = open_paths.into_iter().find(|(_, open)| is_same(open)) {
        return Ok(Found::Open(id));
    }
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let document = Document::open(&path)?;
    Ok(Found::Spec(Box::new(Snapshot::new(document, 0))))
}

#[cfg(test)]
#[path = "../../../tests/state/workspace/opening.rs"]
mod tests;
