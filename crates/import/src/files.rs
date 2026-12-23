use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

use crate::ImportError;

const LARGEST_FILE_MEGABYTES: u64 = 64;
const MOST_BYTES: u64 = 256 * 1024 * 1024;
const MOST_FILES: usize = 20_000;
pub(crate) const DEEPEST_FOLDER: usize = 32;

pub(crate) struct Files {
    root: PathBuf,
    files_left: usize,
    bytes_left: u64,
}

pub(crate) struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub is_folder: bool,
}

impl Files {
    pub fn within(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            files_left: MOST_FILES,
            bytes_left: MOST_BYTES,
        }
    }

    pub fn read(&mut self, path: &Path) -> Result<String, ImportError> {
        let text = read(path)?;
        let left = self.bytes_left.checked_sub(text.len() as u64);
        self.bytes_left = left.ok_or_else(|| ImportError::TooMuch(self.root.clone()))?;
        Ok(text)
    }

    pub fn entries(&mut self, folder: &Path) -> Result<Vec<Entry>, ImportError> {
        let failed = |source| ImportError::Read {
            path: folder.to_owned(),
            source,
        };
        let mut entries = Vec::new();
        for entry in fs::read_dir(folder).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            self.files_left = self
                .files_left
                .checked_sub(1)
                .ok_or_else(|| ImportError::TooMuch(self.root.clone()))?;
            let kind = entry.file_type().map_err(failed)?;
            if kind.is_symlink() {
                continue;
            }
            entries.push(Entry {
                path: entry.path(),
                name: entry.file_name().to_string_lossy().into_owned(),
                is_folder: kind.is_dir(),
            });
        }
        entries.sort_by(|left, right| left.name.cmp(&right.name));
        Ok(entries)
    }
}

pub(crate) fn read(path: &Path) -> Result<String, ImportError> {
    const LIMIT: u64 = LARGEST_FILE_MEGABYTES * 1024 * 1024;
    let failed = |source| ImportError::Read {
        path: path.to_owned(),
        source,
    };
    let mut bytes = Vec::new();
    let file = fs::File::open(path).map_err(failed)?;
    file.take(LIMIT + 1).read_to_end(&mut bytes).map_err(failed)?;
    if bytes.len() as u64 > LIMIT {
        return Err(ImportError::TooLarge {
            path: path.to_owned(),
            limit_megabytes: LARGEST_FILE_MEGABYTES,
        });
    }
    let text = String::from_utf8(bytes).map_err(|_| ImportError::NotUtf8(path.to_owned()))?;
    Ok(match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text,
    })
}
