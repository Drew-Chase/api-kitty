use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};

pub const FILE_NAME: &str = "SHA256SUMS.txt";

pub fn write(directory: &Path) -> Result<()> {
    let listing = list(directory)?;
    let out = directory.join(FILE_NAME);
    fs::write(&out, listing).with_context(|| format!("could not write {}", out.display()))
}

fn list(directory: &Path) -> Result<String> {
    let entries = fs::read_dir(directory).with_context(|| format!("could not read {}", directory.display()))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type()?.is_file() && name != FILE_NAME {
            names.push(name);
        }
    }
    ensure!(
        !names.is_empty(),
        "there is nothing to checksum in {}",
        directory.display()
    );
    names.sort();

    let mut listing = String::new();
    for name in names {
        let data = fs::read(directory.join(&name)).with_context(|| format!("could not read {name}"))?;
        let digest: String = Sha256::digest(data).iter().map(|byte| format!("{byte:02x}")).collect();
        listing.push_str(&format!("{digest}  {name}\n"));
    }
    Ok(listing)
}

#[cfg(test)]
#[path = "../tests/checksums.rs"]
mod tests;
