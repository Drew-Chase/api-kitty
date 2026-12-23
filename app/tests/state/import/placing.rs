use super::*;

#[test]
fn suggested_files_never_take_an_existing_or_shared_name() {
    let folder = tempfile::tempdir().unwrap();
    let at = |name: &str| folder.path().join(name);
    std::fs::write(at("cafe.yaml"), "mine").unwrap();
    let wanted = ["cafe.yaml", "Cafe.yaml", "barn.yaml", "other"].map(at).to_vec();
    let expected = ["cafe-2.yaml", "Cafe-3.yaml", "barn.yaml", "other"].map(at);
    let free = free_paths(wanted);
    assert_eq!(free[0], expected[0]);
    assert_eq!(free[2..], expected[2..]);
    assert_ne!(comparable(&free[1]), comparable(&free[0]));
}

#[test]
fn a_file_that_appeared_meanwhile_is_not_replaced() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("new/cafe.yaml");
    let mut document = Document::new_spec("Cafe", kitten_spec::Format::Yaml);
    write(&mut document, &path, false).unwrap();
    std::fs::write(&path, "mine").unwrap();
    assert!(write(&mut document, &path, false).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "mine");
    write(&mut document, &path, true).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), document.text());
}
