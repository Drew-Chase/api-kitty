use std::sync::Arc;

use gpui_kit::BackgroundExecutor;
use kitten_http::HttpClient;
use kitten_storage::{SessionStore, Settings, Storage};
use thiserror::Error;

use crate::worker::Worker;

const SECRETS_NOT_KEPT: &str = "No system keychain is available, so secrets last until you close the app.";

#[derive(Debug, Error)]
pub enum StartupError {
    #[error("API Kitten can't store its data: {0}")]
    Storage(#[from] kitten_storage::StorageError),
    #[error("API Kitten can't create a temporary folder: {0}")]
    TemporaryFolder(#[from] std::io::Error),
    #[error("API Kitten can't send requests: {0}")]
    Http(#[from] kitten_http::HttpError),
}

pub struct Backend {
    pub storage: Storage,
    pub http: HttpClient,
    pub settings: Settings,
    pub warning: Option<String>,
}

impl Backend {
    pub fn open() -> Result<Self, StartupError> {
        let http = HttpClient::new()?;
        match Storage::open() {
            Ok(storage) => {
                let warning = (!storage.secrets().persists()).then(|| SECRETS_NOT_KEPT.to_owned());
                Ok(Self::new(storage, http, warning))
            }
            Err(error) => {
                let folder = tempfile::Builder::new().prefix("api-kitten-").tempdir()?.keep();
                let storage = Storage::open_at(folder, Arc::new(SessionStore::new()))?;
                let warning = format!("Settings, history and secrets won't be kept after you close the app: {error}.");
                Ok(Self::new(storage, http, Some(warning)))
            }
        }
    }

    fn new(storage: Storage, http: HttpClient, warning: Option<String>) -> Self {
        Self {
            settings: storage.settings(),
            storage,
            http,
            warning,
        }
    }
}

#[derive(Clone)]
pub struct Services {
    pub(crate) files: Worker<Arc<Storage>>,
    pub(crate) secrets: Worker<Arc<Storage>>,
    pub(crate) http: Arc<HttpClient>,
    pub(crate) keeps_secrets: bool,
}

impl Services {
    pub fn new(storage: Storage, http: HttpClient, executor: &BackgroundExecutor) -> Self {
        let storage = Arc::new(storage);
        Self {
            keeps_secrets: storage.secrets().persists(),
            files: Worker::new(Arc::clone(&storage), executor),
            secrets: Worker::new(storage, executor),
            http: Arc::new(http),
        }
    }
}
