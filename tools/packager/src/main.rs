use std::path::PathBuf;

use anyhow::{Result, ensure};
use clap::{Parser, Subcommand};
use packager::artifact::{Format, Platform};
use packager::project::Project;
use packager::{checksums, files, icons, licenses, linux, macos, windows};

#[derive(Parser)]
#[command(about = "Builds the icons, packages and checksums of API Kitten")]
struct Arguments {
    #[arg(long, global = true, default_value = ".", help = "The repository root")]
    root: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Renders the app icon as PNG, ICO and ICNS files")]
    Icons,
    #[command(about = "Packages a release build, in every format of this system when none is named")]
    Package {
        formats: Vec<Format>,
        #[arg(long, help = "The built program, found in the target folder when omitted")]
        binary: Option<PathBuf>,
        #[arg(long, default_value = "dist")]
        out: PathBuf,
    },
    #[command(about = "Writes SHA256SUMS.txt for the files in a folder")]
    Checksums {
        #[arg(default_value = "dist")]
        directory: PathBuf,
    },
    #[command(about = "Writes the licenses of the libraries in the app, needs cargo-about")]
    Licenses {
        #[arg(long, help = "Only fail when the file is out of date")]
        check: bool,
    },
    #[command(about = "Prints the app version, failing when a release tag doesn't match it")]
    Version {
        #[arg(long)]
        tag: Option<String>,
    },
    #[command(about = "Removes packaged files and staging folders")]
    Clean,
}

fn main() -> Result<()> {
    let arguments = Arguments::parse();
    let project = Project::load(&arguments.root)?;
    match arguments.command {
        Command::Icons => icons::write_all(&project.icon_source(), &project.staging("icons")),
        Command::Package { formats, binary, out } => package(&project, formats, binary, &project.root.join(out)),
        Command::Checksums { directory } => checksums::write(&project.root.join(directory)),
        Command::Licenses { check: true } => licenses::check(&project),
        Command::Licenses { check: false } => licenses::write(&project),
        Command::Version { tag } => {
            if let Some(tag) = tag {
                project.check_tag(&tag)?;
            }
            println!("{}", project.version);
            Ok(())
        }
        Command::Clean => {
            files::remove_directory(&project.root.join("dist"))?;
            files::remove_directory(&project.staging(""))
        }
    }
}

fn package(project: &Project, formats: Vec<Format>, binary: Option<PathBuf>, out: &std::path::Path) -> Result<()> {
    let platform = Platform::host()?;
    let formats = if formats.is_empty() {
        Format::all_for(platform.system)
    } else {
        formats
    };
    let binary = binary.unwrap_or_else(|| project.release_binary(platform.system));
    ensure!(
        binary.is_file(),
        "{} is missing. Run `just build` first.",
        binary.display()
    );
    files::create_directory(out)?;

    for format in formats {
        ensure!(
            format.system() == platform.system,
            "{format:?} packages can only be built on {}",
            format.system().name()
        );
        let artifact = out.join(format.file_name(&project.version, platform.arch));
        match format {
            Format::Tarball => linux::tarball(project, &binary, &artifact)?,
            Format::Deb => linux::deb(project, &binary, &artifact)?,
            Format::Rpm => linux::rpm(project, &binary, &artifact)?,
            Format::Appimage => linux::appimage(project, &binary, platform.arch, &artifact)?,
            Format::Flatpak => linux::flatpak(project, &binary, &artifact)?,
            Format::MacosPortable => macos::portable(project, &binary, &artifact)?,
            Format::Dmg => macos::dmg(project, &binary, &artifact)?,
            Format::WindowsPortable => windows::portable(project, &binary, &artifact)?,
            Format::Nsis => windows::nsis(project, &binary, &artifact)?,
            Format::Msi => windows::msi(project, &binary, platform.arch, &artifact)?,
        }
        println!("{}", artifact.display());
    }
    Ok(())
}
