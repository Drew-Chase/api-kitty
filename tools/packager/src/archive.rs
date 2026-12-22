use std::fs::{self, File};
use std::io;
use std::path::Path;

use anyhow::{Context, Result};
use flate2::Compression;
use flate2::write::GzEncoder;
use zip::write::SimpleFileOptions;

pub struct Entry<'a> {
    pub source: &'a Path,
    pub executable: bool,
}

impl<'a> Entry<'a> {
    pub fn program(source: &'a Path) -> Self {
        Self {
            source,
            executable: true,
        }
    }

    pub fn file(source: &'a Path) -> Self {
        Self {
            source,
            executable: false,
        }
    }

    fn mode(&self) -> u32 {
        if self.executable { 0o755 } else { 0o644 }
    }

    fn name_in(&self, folder: &str) -> Result<String> {
        let name = self.source.file_name().and_then(|name| name.to_str());
        let name = name.with_context(|| format!("{} has no usable name", self.source.display()))?;
        Ok(format!("{folder}/{name}"))
    }
}

pub fn tar_gz(out: &Path, folder: &str, entries: &[Entry]) -> Result<()> {
    let file = File::create(out).with_context(|| format!("could not create {}", out.display()))?;
    let mut archive = tar::Builder::new(GzEncoder::new(file, Compression::best()));
    for entry in entries {
        let data = fs::read(entry.source).with_context(|| format!("could not read {}", entry.source.display()))?;
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(entry.mode());
        archive.append_data(&mut header, entry.name_in(folder)?, data.as_slice())?;
    }
    archive.into_inner()?.finish()?;
    Ok(())
}

pub fn zip(out: &Path, folder: &str, entries: &[Entry]) -> Result<()> {
    let file = File::create(out).with_context(|| format!("could not create {}", out.display()))?;
    let mut archive = zip::ZipWriter::new(file);
    for entry in entries {
        let options = SimpleFileOptions::default().unix_permissions(entry.mode());
        archive.start_file(entry.name_in(folder)?, options)?;
        let mut source =
            File::open(entry.source).with_context(|| format!("could not read {}", entry.source.display()))?;
        io::copy(&mut source, &mut archive)?;
    }
    archive.finish()?;
    Ok(())
}

#[cfg(test)]
#[path = "../tests/archive.rs"]
mod tests;
