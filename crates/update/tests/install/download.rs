use super::*;

#[test]
fn a_share_stays_between_nothing_and_everything() {
    assert_eq!(share(5, Some(10)), 0.5);
    assert_eq!(share(20, Some(10)), 1.);
    assert_eq!(share(5, Some(0)), 0.);
    assert_eq!(share(5, None), 0.);
}

#[test]
fn only_earlier_updates_are_cleared_away() {
    let folder = tempfile::tempdir().unwrap();
    let (ours, theirs) = (folder.path().join("api-kitten-update-1"), folder.path().join("photos"));
    fs::create_dir(&ours).unwrap();
    fs::create_dir(&theirs).unwrap();
    remove_earlier_downloads(folder.path());
    assert!(!ours.exists() && theirs.exists());
}
