use std::time::Duration;

use self_update::backends::github::ReleaseList;

use crate::{Release, Releases, UpdateError};

const LIST_TIMEOUT: Duration = Duration::from_secs(20);
const GITHUB: &str = "https://api.github.com";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseSource {
    pub(crate) owner: String,
    pub(crate) repository: String,
    pub(crate) api: String,
}

impl ReleaseSource {
    pub fn github(owner: impl Into<String>, repository: impl Into<String>) -> Self {
        Self {
            owner: owner.into(),
            repository: repository.into(),
            api: GITHUB.to_owned(),
        }
    }

    pub fn at(self, api: impl Into<String>) -> Self {
        Self {
            api: api.into(),
            ..self
        }
    }

    pub fn page(&self) -> String {
        format!("https://github.com/{}/{}/releases", self.owner, self.repository)
    }

    pub fn fetch(&self) -> Result<Releases, UpdateError> {
        let list = ReleaseList::configure()
            .repo_owner(&self.owner)
            .repo_name(&self.repository)
            .api_base_url(&self.api)
            .timeout(LIST_TIMEOUT)
            .build()
            .map_err(UpdateError::List)?;
        let found = list.fetch().map_err(UpdateError::List)?;
        Ok(Releases::new(found.all().iter().filter_map(Release::read).collect()))
    }
}

#[cfg(test)]
#[path = "../tests/source.rs"]
mod tests;
