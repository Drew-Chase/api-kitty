use std::path::PathBuf;

use kitten_http::HttpError;
use kitten_spec::SpecError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("Couldn't read {}: {source}. Check that it exists and that you can open it.", .path.display())]
    Read { path: PathBuf, source: std::io::Error },
    #[error("{} is larger than {limit_megabytes} MB, so it can't be imported.", .path.display())]
    TooLarge { path: PathBuf, limit_megabytes: u64 },
    #[error("{} holds too many files or folders to import. Choose the collection's own folder.", .0.display())]
    TooMuch(PathBuf),
    #[error("{} isn't UTF-8 text, so it can't be imported.", .0.display())]
    NotUtf8(PathBuf),
    #[error("{} can't be read: {message}", .path.display())]
    Malformed { path: PathBuf, message: String },
    #[error("{} isn't a Bruno, Postman or Insomnia collection. Export the collection again and choose that file.", .0.display())]
    Unrecognized(PathBuf),
    #[error("{0} is no longer in Insomnia's files. Look for collections again.")]
    Gone(String),
    #[error("Postman didn't accept the API key. Check the key and the region, or create a new key in Postman.")]
    KeyRejected,
    #[error("Postman is limiting how often this key can be used. Wait a minute and try again.")]
    RateLimited,
    #[error("Postman answered with status {0}. Try again later, or export the collection and choose the file.")]
    PostmanStatus(u16),
    #[error("Postman sent an answer that can't be read. Export the collection and choose the file instead.")]
    PostmanAnswer,
    #[error("The collection is too large to download. Export it from Postman and choose the file instead.")]
    PostmanTooLarge,
    #[error("Couldn't reach Postman. {0}")]
    Http(#[from] HttpError),
    #[error("{0}")]
    Spec(#[from] SpecError),
}
