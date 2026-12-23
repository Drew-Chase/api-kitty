use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use crate::files;
use crate::project::Project;

const RULE: &str = "================================================================================";
const THIN_RULE: &str = "--------------------------------------------------------------------------------";
const NESTED_LICENSES: [(&str, &str); 1] = [("aws-lc-sys", "aws-lc/LICENSE")];

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Library>,
}

#[derive(Deserialize)]
struct Library {
    name: String,
    version: String,
    manifest_path: PathBuf,
}

pub fn write(project: &Project) -> Result<()> {
    let path = project.third_party_licenses();
    fs::write(&path, generate(project)?).with_context(|| format!("could not write {}", path.display()))
}

pub fn check(project: &Project) -> Result<()> {
    let path = project.third_party_licenses();
    let current = fs::read_to_string(&path).with_context(|| format!("could not read {}", path.display()))?;
    ensure!(
        current == generate(project)?,
        "{} is out of date. Run `just licenses` and commit it.",
        path.display()
    );
    Ok(())
}

fn generate(project: &Project) -> Result<String> {
    files::run(
        Command::new("cargo")
            .current_dir(&project.root)
            .args(["fetch", "--locked"]),
    )?;
    let mut about = Command::new("cargo");
    about
        .current_dir(&project.root)
        .args(["about", "generate", "--locked", "--offline", "--fail"])
        .args(["--manifest-path", "app/Cargo.toml"])
        .args(["--config", "packaging/licenses/about.toml"])
        .arg("packaging/licenses/template.hbs");
    let licenses = output(&mut about)?;
    let mut listing = Command::new("cargo");
    listing
        .current_dir(&project.root)
        .args(["metadata", "--format-version", "1", "--locked", "--offline"]);
    let metadata: Metadata = serde_json::from_str(&output(&mut listing)?).context("could not read cargo metadata")?;
    let notices = extra_notices(&licenses, &metadata.packages)?;
    Ok(tidy(&(licenses + &notices)))
}

fn extra_notices(licenses: &str, libraries: &[Library]) -> Result<String> {
    let mut notices: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for library in libraries.iter().filter(|library| is_listed(licenses, library)) {
        let Some(folder) = library.manifest_path.parent() else {
            continue;
        };
        for path in notice_files(folder, &library.name)? {
            let text = fs::read_to_string(&path).with_context(|| format!("could not read {}", path.display()))?;
            let owner = format!("- {} {}", library.name, library.version);
            notices.entry(tidy(&text)).or_default().push(owner);
        }
    }
    let mut sections: Vec<_> = notices.into_iter().map(|(text, owners)| (owners, text)).collect();
    sections.sort();
    let sections = sections.into_iter().map(|(owners, text)| {
        let owners = owners.join("\n");
        format!("\n{RULE}\nNotices that come with\n\n{owners}\n{THIN_RULE}\n\n{text}")
    });
    Ok(sections.collect())
}

fn is_listed(licenses: &str, library: &Library) -> bool {
    let line = format!("- {} {}", library.name, library.version);
    let mut listed = licenses.lines().filter_map(|listed| listed.strip_prefix(&line));
    listed.any(|rest| rest.is_empty() || rest.starts_with(' '))
}

fn notice_files(folder: &Path, library: &str) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).with_context(|| format!("could not read {}", folder.display()))? {
        let path = entry?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if is_notice(&name) && path.is_file() {
            found.push(path);
        }
    }
    let nested = NESTED_LICENSES.iter().filter(|(owner, _)| *owner == library);
    found.extend(nested.map(|(_, path)| folder.join(path)));
    found.sort();
    Ok(found)
}

fn is_notice(name: &str) -> bool {
    let name = name.to_ascii_uppercase().replace(['-', '_'], "");
    name.contains("THIRDPARTY") || name.contains("LUCIDE") && name.starts_with("LICENSE") || {
        let stem = name.split('.').next().unwrap_or_default();
        matches!(stem, "NOTICE" | "NOTICES" | "COPYRIGHT")
    }
}

fn tidy(text: &str) -> String {
    let lines: Vec<_> = text.lines().map(str::trim_end).collect();
    format!("{}\n", lines.join("\n").trim_matches('\n'))
}

fn output(command: &mut Command) -> Result<String> {
    let name = format!("{command:?}");
    let output = command.output().with_context(|| format!("could not start {name}"))?;
    let errors = String::from_utf8_lossy(&output.stderr);
    ensure!(output.status.success(), "{name} failed. {errors}");
    String::from_utf8(output.stdout).with_context(|| format!("{name} wrote text that is not UTF-8"))
}

#[cfg(test)]
#[path = "../tests/licenses.rs"]
mod tests;
