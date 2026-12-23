mod download;
mod finish;
mod package;
mod replace;

use crate::{Installation, Release, ReleaseSource, UpdateError};

pub use finish::Finish;

pub fn install(
    source: &ReleaseSource,
    release: &Release,
    installation: &Installation,
    on_progress: impl Fn(f32) + Send + Sync + 'static,
) -> Result<Finish, UpdateError> {
    let name = installation
        .asset_name(&release.version)
        .ok_or(UpdateError::Unmanaged)?;
    let asset = release.asset(&name).ok_or(UpdateError::NoDownload)?;
    match installation {
        Installation::Tarball(program) | Installation::AppImage(program) | Installation::WindowsPortable(program) => {
            replace::program(source, release, &name, program, installation, on_progress)?;
            Ok(Finish::Restart(program.clone()))
        }
        Installation::MacBundle(bundle) => {
            replace::bundle(source, release, &name, bundle, on_progress)?;
            Ok(Finish::Restart(bundle.clone()))
        }
        Installation::Deb(program) => {
            package::install_deb(&download::verified(release, asset, on_progress)?)?;
            Ok(Finish::Restart(program.clone()))
        }
        Installation::Rpm(program) => {
            package::install_rpm(&download::verified(release, asset, on_progress)?)?;
            Ok(Finish::Restart(program.clone()))
        }
        Installation::WindowsSetup(_) => {
            let installer = download::verified(release, asset, on_progress)?.keep();
            Ok(Finish::RunSetup(installer))
        }
        Installation::WindowsMsi(program) => {
            let installer = download::verified(release, asset, on_progress)?.keep();
            Ok(Finish::RunMsi {
                installer,
                program: program.clone(),
            })
        }
        Installation::Unmanaged => Err(UpdateError::Unmanaged),
    }
}

#[cfg(test)]
#[path = "../tests/install.rs"]
mod tests;
