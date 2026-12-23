use std::path::PathBuf;

use thiserror::Error;

use crate::{Format, Pointer};

#[derive(Debug, Error)]
pub enum SpecError {
    #[error("Line {line}: {message} Fix it in the source view, then try again.")]
    Syntax { line: usize, message: String },
    #[error("\"{0}\" isn't a JSON pointer. Start it with / and write ~ as ~0 and / as ~1.")]
    InvalidPointer(String),
    #[error("There is nothing at {0}. Check that it hasn't been removed or renamed.")]
    NotFound(Pointer),
    #[error("{0} is already in use. Choose a different name.")]
    AlreadyExists(Pointer),
    #[error("{0} holds a single value, so nothing can be added inside it. Replace the value first.")]
    NotAContainer(Pointer),
    #[error("{0} doesn't have a name that can be changed.")]
    NotAKey(Pointer),
    #[error(
        "{0} is shared through a YAML anchor, so changing it here would change other places. Edit it in the source view."
    )]
    Shared(Pointer),
    #[error("{0} couldn't be changed without disturbing the rest of the file. Edit it in the source view.")]
    UnsafeEdit(Pointer),
    #[error("This is a Swagger 2 file. API Kitten opens OpenAPI 3.0 and 3.1, so convert it to OpenAPI 3 first.")]
    Swagger2,
    #[error("\"{0}\" can't be a schema name. Use letters, numbers, dots, dashes and underscores.")]
    InvalidSchemaName(String),
    #[error("\"{0}\" can't be a path. Start it with /.")]
    InvalidPath(String),
    #[error(
        "{path} takes its operations from {reference}, which other paths may use too. Add the operation there instead."
    )]
    SharedPath { path: String, reference: String },
    #[error("{0} isn't an operation. Choose a method under a path.")]
    NotAnOperation(Pointer),
    #[error("The file has changed since this fix was suggested. Check the problems again.")]
    FixOutOfDate,
    #[error("This spec hasn't been saved yet. Choose where to save it.")]
    NoPath,
    #[error("{} was changed by another program. Reload it, or overwrite it to keep your version.", .0.display())]
    ChangedOnDisk(PathBuf),
    #[error("This spec is written in {format}, so it can't be saved as {}. Choose a name ending in {}.", .path.display(), .format.extensions())]
    WrongExtension { path: PathBuf, format: Format },
    #[error("{} is larger than {limit_megabytes} MB. Split it into smaller files.", .path.display())]
    TooLarge { path: PathBuf, limit_megabytes: u64 },
    #[error("{} isn't UTF-8 text. Save it as UTF-8 and open it again.", .0.display())]
    NotUtf8(PathBuf),
    #[error("Couldn't read {}: {source}. Check that it exists and that you can open it.", .path.display())]
    Read { path: PathBuf, source: std::io::Error },
    #[error("Couldn't save {}: {source}. Check the folder's permissions and free space.", .path.display())]
    Write { path: PathBuf, source: std::io::Error },
}
