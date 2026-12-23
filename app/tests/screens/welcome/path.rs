use super::*;

#[test]
fn short_paths_are_unchanged() {
    assert_eq!(shorten_path("D:\\specs\\weather.yaml", 40), "D:\\specs\\weather.yaml");
}

#[test]
fn long_paths_keep_the_file_name() {
    let shortened = shorten_path("D:\\work\\billing\\team\\services\\billing-api.json", 24);
    assert!(shortened.ends_with("\\billing-api.json"), "{shortened}");
    assert_eq!(shortened.chars().count(), 24);
}

#[test]
fn the_start_is_cut_with_an_ellipsis() {
    let shortened = shorten_path("/home/drew/projects/api/openapi.yaml", 20);
    assert!(shortened.starts_with('/'));
    assert!(shortened.contains('…'));
    assert!(shortened.ends_with("/openapi.yaml"));
}

#[test]
fn a_file_name_longer_than_the_limit_keeps_its_end() {
    let shortened = shorten_path("/specs/a-very-long-file-name-for-testing.yaml", 12);
    assert_eq!(shortened.chars().count(), 12);
    assert!(shortened.starts_with('…'));
    assert!(shortened.ends_with("esting.yaml"));
}

#[test]
fn multibyte_characters_are_not_split() {
    let shortened = shorten_path("/données/café/spécification-très-longue.yaml", 18);
    assert_eq!(shortened.chars().count(), 18);
    assert!(shortened.ends_with("longue.yaml"));
}

#[test]
fn the_end_of_a_path_shows_its_folder() {
    assert_eq!(end_of_path("C:/work/cats/a.yaml", 12), "…cats/a.yaml");
    assert_eq!(end_of_path("a.yaml", 12), "a.yaml");
}
