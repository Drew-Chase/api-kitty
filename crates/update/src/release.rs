use jiff::Timestamp;
use semver::Version;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub published_at: Option<Timestamp>,
    pub notes: String,
    pub page: Option<String>,
    pub assets: Vec<Asset>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Releases(Vec<Release>);

impl Release {
    pub(crate) fn read(release: &self_update::Release) -> Option<Self> {
        let assets = release.assets().iter().map(|asset| Asset {
            name: asset.name().to_owned(),
            url: asset.download_url().to_owned(),
        });
        Some(Self {
            version: Version::parse(release.version()).ok()?,
            published_at: release.date().parse().ok(),
            notes: release.body().unwrap_or_default().trim().to_owned(),
            page: release
                .release_notes_url()
                .filter(|page| page.starts_with("https://"))
                .map(str::to_owned),
            assets: assets.collect(),
        })
    }

    pub(crate) fn asset(&self, name: &str) -> Option<&Asset> {
        self.assets.iter().find(|asset| asset.name == name)
    }
}

impl Releases {
    pub fn new(mut releases: Vec<Release>) -> Self {
        releases.sort_by(|a, b| b.version.cmp(&a.version));
        releases.dedup_by(|a, b| a.version == b.version);
        Self(releases)
    }

    pub fn all(&self) -> &[Release] {
        &self.0
    }

    pub fn update_for(&self, current: &Version) -> Option<&Release> {
        let accepts_previews = !current.pre.is_empty();
        self.0
            .iter()
            .find(|release| accepts_previews || release.version.pre.is_empty())
            .filter(|release| release.version > *current)
    }

    pub fn position_of(&self, current: &Version) -> Option<usize> {
        let at_or_before = self.0.iter().position(|release| release.version <= *current);
        at_or_before.or_else(|| self.0.len().checked_sub(1))
    }
}

#[cfg(test)]
#[path = "../tests/release.rs"]
mod tests;
