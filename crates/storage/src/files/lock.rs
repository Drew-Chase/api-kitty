use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;

use super::atomic::create_private_dir;

pub(crate) struct DirLock {
    _file: File,
}

impl DirLock {
    pub(crate) fn acquire(folder: &Path) -> io::Result<Self> {
        Self::acquire_named(folder, ".lock")
    }

    pub(crate) fn acquire_named(folder: &Path, name: &str) -> io::Result<Self> {
        create_private_dir(folder)?;
        let mut options = OpenOptions::new();
        options.create(true).truncate(false).write(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let file = options.open(folder.join(name))?;
        file.lock()?;
        Ok(Self { _file: file })
    }
}

#[cfg(test)]
#[path = "../../tests/files/lock.rs"]
mod tests;
