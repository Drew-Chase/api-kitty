use kitten_update::{Release, Releases, Version};

pub fn version(text: &str) -> Version {
    Version::parse(text).unwrap()
}

pub fn releases(versions: &[&str]) -> Releases {
    let release = |text: &&str| Release {
        version: version(text),
        published_at: "2026-12-22T10:00:00Z".parse().ok(),
        notes: format!("## Notes for {text}\n\n- One\n- Two"),
        page: Some(format!("https://example.com/{text}")),
        assets: Vec::new(),
    };
    Releases::new(versions.iter().map(release).collect())
}
