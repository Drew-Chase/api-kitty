mod in_place;

use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use crate::{Format, SpecError};

const MAX_MEGABYTES: u64 = 64;
const MAX_BYTES: u64 = MAX_MEGABYTES * 1024 * 1024;

pub(crate) fn read(path: &Path) -> Result<String, SpecError> {
    let bytes = read_bytes(path).map_err(|source| SpecError::Read {
        path: path.to_owned(),
        source,
    })?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(SpecError::TooLarge {
            path: path.to_owned(),
            limit_megabytes: MAX_MEGABYTES,
        });
    }
    String::from_utf8(bytes).map_err(|_| SpecError::NotUtf8(path.to_owned()))
}

fn read_bytes(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub(crate) fn differs(path: &Path, text: &str) -> Result<bool, SpecError> {
    match read_bytes(path) {
        Ok(bytes) => Ok(bytes != text.as_bytes()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(source) => Err(SpecError::Read {
            path: path.to_owned(),
            source,
        }),
    }
}

pub(crate) fn write(path: &Path, text: &str) -> Result<(), SpecError> {
    replace_file(path, text).map_err(|source| SpecError::Write {
        path: path.to_owned(),
        source,
    })
}

fn replace_file(path: &Path, text: &str) -> io::Result<()> {
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let permissions = fs::metadata(&target).ok().map(|metadata| metadata.permissions());
    if permissions.as_ref().is_some_and(fs::Permissions::readonly) {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "the file is read-only"));
    }
    match swap_in_temporary_file(&target, text, permissions) {
        Err(error) if folder_refuses_new_files(&error) => in_place::write(&target, text.as_bytes()),
        outcome => outcome,
    }
}

fn swap_in_temporary_file(target: &Path, text: &str, permissions: Option<fs::Permissions>) -> io::Result<()> {
    let mut temporary = temporary_file_beside(target)?;
    temporary.write_all(text.as_bytes())?;
    if let Some(permissions) = permissions {
        temporary.as_file().set_permissions(permissions)?;
    }
    temporary.as_file().sync_all()?;
    temporary.persist(target)?;
    Ok(())
}

fn folder_refuses_new_files(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::PermissionDenied
            | io::ErrorKind::ReadOnlyFilesystem
            | io::ErrorKind::CrossesDevices
            | io::ErrorKind::Unsupported
    )
}

fn temporary_file_beside(target: &Path) -> io::Result<tempfile::NamedTempFile> {
    let folder = match target.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder.to_owned(),
        _ => PathBuf::from("."),
    };
    let mut builder = tempfile::Builder::new();
    builder.prefix(".api-kitten-");
    #[cfg(unix)]
    let builder = builder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o666));
    builder.tempfile_in(folder)
}

pub(crate) fn format_of(path: &Path, text: &str) -> Format {
    format_from_extension(path).unwrap_or_else(|| {
        if text.trim_start_matches('\u{feff}').trim_start().starts_with('{') {
            Format::Json
        } else {
            Format::Yaml
        }
    })
}

pub(crate) fn check_extension(path: &Path, format: Format) -> Result<(), SpecError> {
    match format_from_extension(path) {
        Some(expected) if expected != format => Err(SpecError::WrongExtension {
            path: path.to_owned(),
            format,
        }),
        _ => Ok(()),
    }
}

fn format_from_extension(path: &Path) -> Option<Format> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    match extension.as_str() {
        "json" => Some(Format::Json),
        "yaml" | "yml" => Some(Format::Yaml),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../tests/files.rs"]
mod tests;
