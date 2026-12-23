use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

use self_update::{Checksum, Download, http::header::ACCEPT};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

use crate::UpdateError;
use crate::release::{Asset, Release};

pub const CHECKSUMS: &str = "SHA256SUMS.txt";
pub const LARGEST_DOWNLOAD: u64 = 512 * 1024 * 1024;
pub const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const LARGEST_CHECKSUMS: u64 = 1024 * 1024;
const FOLDER_PREFIX: &str = "api-kitten-update-";

#[derive(Debug)]
pub struct Downloaded {
    folder: TempDir,
    pub path: PathBuf,
}

impl Downloaded {
    pub fn keep(self) -> PathBuf {
        let _ = self.folder.keep();
        self.path
    }
}

pub fn verified(
    release: &Release,
    asset: &Asset,
    on_progress: impl Fn(f32) + Send + Sync + 'static,
) -> Result<Downloaded, UpdateError> {
    let expected = expected_digest(release, &asset.name)?;
    if cfg!(windows) {
        remove_earlier_downloads(&std::env::temp_dir());
    }
    let folder = tempfile::Builder::new()
        .prefix(FOLDER_PREFIX)
        .tempdir()
        .map_err(|source| write_error(&std::env::temp_dir(), source))?;
    let path = folder.path().join(&asset.name);
    let mut file = File::create_new(&path).map_err(|source| write_error(&path, source))?;
    let mut download = Download::from_url(&asset.url);
    download
        .request_header(ACCEPT, "application/octet-stream")
        .timeout(DOWNLOAD_TIMEOUT)
        .max_download_size(LARGEST_DOWNLOAD)
        .progress_callback(move |done, total| on_progress(share(done, total)));
    download.download_to(&mut file).map_err(UpdateError::Download)?;
    file.sync_all().map_err(|source| write_error(&path, source))?;
    drop(file);
    if digest_of(&path).map_err(|source| write_error(&path, source))? != expected {
        return Err(UpdateError::Damaged);
    }
    Ok(Downloaded { folder, path })
}

pub fn share(done: u64, total: Option<u64>) -> f32 {
    match total {
        Some(total) if total > 0 => (done as f64 / total as f64).clamp(0., 1.) as f32,
        _ => 0.,
    }
}

fn expected_digest(release: &Release, name: &str) -> Result<String, UpdateError> {
    let checksums = release.asset(CHECKSUMS).ok_or(UpdateError::NoChecksum)?;
    let mut text = Vec::new();
    Download::from_url(&checksums.url)
        .request_header(ACCEPT, "application/octet-stream")
        .timeout(DOWNLOAD_TIMEOUT)
        .max_download_size(LARGEST_CHECKSUMS)
        .download_to(&mut text)
        .map_err(UpdateError::Download)?;
    match Checksum::from_sums_file(&String::from_utf8_lossy(&text), name) {
        Ok(Checksum::Sha256(digest)) => Ok(digest.trim().to_ascii_lowercase()),
        _ => Err(UpdateError::NoChecksum),
    }
}

fn digest_of(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        match file.read(&mut buffer)? {
            0 => break,
            read => hasher.update(&buffer[..read]),
        }
    }
    Ok(hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}

fn remove_earlier_downloads(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    let is_ours = |name: &std::ffi::OsStr| name.to_string_lossy().starts_with(FOLDER_PREFIX);
    for entry in entries.flatten().filter(|entry| is_ours(&entry.file_name())) {
        if let Err(error) = fs::remove_dir_all(entry.path()) {
            tracing::debug!("an earlier download was not removed: {error}");
        }
    }
}

fn write_error(path: &Path, source: io::Error) -> UpdateError {
    UpdateError::Write {
        path: path.to_owned(),
        source,
    }
}

#[cfg(test)]
#[path = "../../tests/install/download.rs"]
mod tests;
