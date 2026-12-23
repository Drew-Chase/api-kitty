use std::path::{Path, PathBuf};
use std::sync::Arc;

use directories::BaseDirs;
use gpui_kit::BackgroundExecutor;
use kitten_http::HttpClient;
use kitten_storage::{SessionStore, Settings, Storage, WindowPlacement};
use thiserror::Error;

use crate::worker::Worker;

const FLATPAK_MARK: &str = "/.flatpak-info";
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
    pub window: Option<WindowPlacement>,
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
            window: storage.window(),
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
    pub(crate) other_apps: Option<PathBuf>,
    pub(crate) collections: PathBuf,
    pub(crate) can_save_beside_sources: bool,
    pub(crate) postman_address: Option<String>,
}

impl Services {
    pub fn new(storage: Storage, http: HttpClient, executor: &BackgroundExecutor) -> Self {
        let storage = Arc::new(storage);
        Self {
            collections: storage.collections_folder(),
            can_save_beside_sources: !is_flatpak(),
            keeps_secrets: storage.secrets().persists(),
            files: Worker::new(Arc::clone(&storage), executor),
            secrets: Worker::new(storage, executor),
            http: Arc::new(http),
            other_apps: None,
            postman_address: None,
        }
    }

    pub fn with_other_apps(self, folder: Option<PathBuf>) -> Self {
        Self {
            other_apps: folder,
            ..self
        }
    }
}

fn is_flatpak() -> bool {
    Path::new(FLATPAK_MARK).exists()
}

pub fn folder_of_other_apps() -> Option<PathBuf> {
    if is_flatpak() {
        return None;
    }
    BaseDirs::new().map(|folders| folders.config_dir().to_owned())
}
