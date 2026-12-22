use std::path::Path;

use super::*;

fn key(scheme: &str, field: &str) -> SecretKey {
    SecretKey {
        spec: SpecKey::for_path(Path::new("spec.yaml")),
        scheme: scheme.to_owned(),
        field: field.to_owned(),
    }
}

#[test]
fn separators_in_names_do_not_collide() {
    assert_ne!(key("a/b", "c").account(), key("a", "b/c").account());
}
