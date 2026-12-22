use std::{
    fs,
    io::{self, Read, Seek, Write},
    path::Path,
};

pub(super) trait Rewritable: Read + Write + Seek {
    fn resize(&mut self, length: u64) -> io::Result<()>;
    fn sync(&mut self) -> io::Result<()>;
}

impl Rewritable for fs::File {
    fn resize(&mut self, length: u64) -> io::Result<()> {
        self.set_len(length)
    }

    fn sync(&mut self) -> io::Result<()> {
        self.sync_all()
    }
}

pub(super) fn write(target: &Path, bytes: &[u8]) -> io::Result<()> {
    let is_new = !target.exists();
    let mut options = fs::OpenOptions::new();
    let mut file = options.read(true).write(true).create_new(is_new).open(target)?;
    let outcome = rewrite(&mut file, bytes);
    if is_new && outcome.is_err() {
        fs::remove_file(target).ok();
    }
    outcome
}

pub(super) fn rewrite(file: &mut impl Rewritable, bytes: &[u8]) -> io::Result<()> {
    let mut original = Vec::new();
    file.read_to_end(&mut original)?;
    let Err(error) = overwrite(file, bytes) else {
        return Ok(());
    };
    match overwrite(file, &original) {
        Ok(()) => Err(error),
        Err(_) => Err(io::Error::new(
            error.kind(),
            format!("{error}, and the old contents couldn't be put back. Save a copy somewhere else now"),
        )),
    }
}

fn overwrite(file: &mut impl Rewritable, bytes: &[u8]) -> io::Result<()> {
    file.rewind()?;
    file.write_all(bytes)?;
    file.resize(bytes.len() as u64)?;
    file.sync()
}

#[cfg(test)]
#[path = "../../tests/files/in_place.rs"]
mod tests;
