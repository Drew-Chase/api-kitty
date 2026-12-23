mod memory_store;
mod releases;
mod server;

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use gpui_kit::{App, Entity, EventEmitter, TestAppContext};
use kitten_http::HttpClient;
use kitten_spec::{Document, Format, Method, Operation, Pointer};
use kitten_storage::{SecretStore, Storage};
use tempfile::TempDir;

use crate::file_picker::{Choice, FilePicker};
use crate::services::Services;
use crate::state::{AppState, OpenDocument, OperationKey, RequestSession, Snapshot};

pub use memory_store::MemoryStore;
pub use releases::{releases, version};
pub use server::{MockServer, Reply};

pub const SPEC: &str = "\
openapi: 3.0.3
info: { title: Whiskers, version: '1' }
servers:
  - url: http://localhost:1 # local
    description: Local
  - url: https://{region}.whisker.example/v1
    description: Staging
    variables:
      region: { default: eu, enum: [eu, us] }
paths:
  /cats/{catId}:
    get:
      tags: [cats]
      summary: Get a cat
      parameters:
        - { name: catId, in: path, required: true, schema: { type: string }, example: cat_mochi }
        - { name: include, in: query, schema: { type: array, items: { type: string } } }
        - { name: accessToken, in: query, schema: { type: string } }
      responses:
        '200':
          description: The cat
          content:
            application/json:
              schema: { $ref: '#/components/schemas/Cat' }
  /visits:
    post:
      tags: [visits]
      summary: Book a visit
      security:
        - cafeToken: []
      requestBody:
        required: true
        content:
          application/json:
            schema: { $ref: '#/components/schemas/Cat' }
      responses:
        '201':
          description: Booked
components:
  schemas:
    Cat:
      type: object
      required: [name]
      properties:
        name: { type: string, example: Mochi }
  securitySchemes:
    cafeToken: { type: http, scheme: bearer }
    cafeLogin: { type: http, scheme: basic }
    cafeKey: { type: apiKey, in: query, name: key }
";

const PATIENCE: Duration = Duration::from_secs(10);

pub struct TestApp {
    pub state: AppState,
    pub store: MemoryStore,
    pub picker: FakePicker,
    folder: TempDir,
}

#[derive(Clone, Default)]
pub struct FakePicker {
    pub answer: Rc<RefCell<Option<PathBuf>>>,
    pub asked: Rc<Cell<usize>>,
}

impl FakePicker {
    fn choice(&self) -> Choice {
        self.asked.set(self.asked.get() + 1);
        let answer = self.answer.borrow().clone();
        Box::pin(async move { answer })
    }
}

impl FilePicker for FakePicker {
    fn choose_spec(&self) -> Choice {
        self.choice()
    }

    fn choose_file(&self) -> Choice {
        self.choice()
    }

    fn choose_collection(&self) -> Choice {
        self.choice()
    }

    fn choose_folder(&self) -> Choice {
        self.choice()
    }

    fn choose_destination(&self) -> Choice {
        self.choice()
    }

    fn choose_save_path(&self, _: Option<&Path>, _: &str, _: Format) -> Choice {
        self.choice()
    }
}

impl TestApp {
    pub fn start(cx: &mut TestAppContext) -> Self {
        Self::start_in(tempfile::tempdir().unwrap(), MemoryStore::default(), cx)
    }

    pub fn start_in(folder: TempDir, store: MemoryStore, cx: &mut TestAppContext) -> Self {
        let picker = FakePicker::default();
        let secrets: Arc<dyn SecretStore> = Arc::new(store.clone());
        let storage = Storage::open_at(folder.path().join("data"), secrets).unwrap();
        let settings = storage.settings();
        let state = cx.update(|cx| {
            gpui_kit::init(cx);
            kitten_ui::init(cx);
            let services = Services::new(storage, HttpClient::new().unwrap(), cx.background_executor());
            AppState::start(services, settings, Rc::new(picker.clone()), cx)
        });
        cx.executor().allow_parking();
        cx.run_until_parked();
        Self {
            state,
            store,
            picker,
            folder,
        }
    }

    pub fn restart(self, cx: &mut TestAppContext) -> Self {
        let Self {
            state, store, folder, ..
        } = self;
        drop(state);
        Self::start_in(folder, store, cx)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.folder.path().join(name)
    }

    pub fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.path(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    pub fn stored_text(&self) -> String {
        all_text(&self.path("data"))
    }

    pub fn open(&self, path: &Path, cx: &mut TestAppContext) -> Entity<OpenDocument> {
        let path = path.to_owned();
        self.state
            .workspace
            .update(cx, |workspace, cx| workspace.open(path, cx));
        cx.run_until_parked();
        self.active(cx)
    }

    pub fn open_text(&self, text: &str, cx: &mut TestAppContext) -> Entity<OpenDocument> {
        let path = self.write("spec.yaml", text);
        self.open(&path, cx)
    }

    pub fn active(&self, cx: &mut TestAppContext) -> Entity<OpenDocument> {
        cx.read(|cx| self.state.active_document(cx))
            .expect("a document is open")
    }
}

fn all_text(folder: &Path) -> String {
    let entries = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    entries
        .map(|path| {
            if path.is_dir() {
                all_text(&path)
            } else {
                std::fs::read_to_string(&path).unwrap_or_default()
            }
        })
        .collect()
}

pub fn record_events<T, E>(entity: &Entity<T>, cx: &mut TestAppContext) -> Rc<RefCell<Vec<E>>>
where
    T: EventEmitter<E> + 'static,
    E: Clone + 'static,
{
    let events = Rc::new(RefCell::new(Vec::new()));
    let recorded = Rc::clone(&events);
    cx.update(|cx: &mut App| {
        cx.subscribe(entity, move |_, event: &E, _| recorded.borrow_mut().push(event.clone()))
            .detach();
    });
    events
}

pub fn wait(duration: Duration, cx: &mut TestAppContext) {
    cx.executor().advance_clock(duration);
    cx.run_until_parked();
}

pub fn wait_until(cx: &mut TestAppContext, mut is_done: impl FnMut(&mut TestAppContext) -> bool) {
    let deadline = Instant::now() + PATIENCE;
    loop {
        cx.run_until_parked();
        if is_done(cx) {
            return;
        }
        assert!(Instant::now() < deadline, "nothing happened in time");
        thread::sleep(Duration::from_millis(2));
    }
}

pub fn wait_for_answer(session: &Entity<RequestSession>, cx: &mut TestAppContext) {
    wait_until(cx, |cx| !session.read_with(cx, |session, _| session.is_sending()));
}

pub fn spec(text: &str) -> Document {
    Document::parse(text, Format::Yaml).unwrap()
}

pub fn snapshot(text: &str) -> Snapshot {
    Snapshot::new(spec(text), 0)
}

pub fn operation(spec: &Document, method: Method, path: &str) -> Operation {
    let key = OperationKey::new(method, path);
    let mut operations = spec.operations().into_iter();
    operations.find(|operation| OperationKey::of(operation) == key).unwrap()
}

pub fn at(pointer: &str) -> Pointer {
    Pointer::parse(pointer).unwrap()
}

pub fn get_cat() -> OperationKey {
    OperationKey::new(Method::Get, "/cats/{catId}")
}

pub fn book_visit() -> OperationKey {
    OperationKey::new(Method::Post, "/visits")
}
