use std::{collections::HashSet, fs, path::Path};

use super::Icon;

#[test]
fn every_icon_parses_and_draws_something() {
    for icon in Icon::ALL {
        assert!(!icon.sprite().is_blank(), "{} is blank", icon.name());
        assert_eq!(icon.sprite().dimensions(), (8., 8.), "{}", icon.name());
    }
}

#[test]
fn every_icon_file_has_a_variant() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.design/assets/icons");
    let files: HashSet<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| {
            entry
                .unwrap()
                .path()
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let variants: HashSet<_> = Icon::ALL.iter().map(|icon| icon.name().to_owned()).collect();
    assert_eq!(files, variants);
}
