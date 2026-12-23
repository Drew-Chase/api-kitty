mod error;
mod install;
mod installation;
mod release;
mod source;

pub use error::UpdateError;
pub use install::{Finish, install};
pub use installation::Installation;
pub use release::{Asset, Release, Releases};
pub use semver::Version;
pub use source::ReleaseSource;

#[cfg(test)]
#[path = "../tests/support.rs"]
mod support;
