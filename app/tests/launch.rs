use std::path::PathBuf;

use super::Launch;

fn launch(arguments: &[&str]) -> Launch {
    Launch::from_arguments(arguments.iter().map(Into::into))
}

#[test]
fn version_and_help_win_over_a_spec() {
    assert_eq!(launch(&["spec.yaml", "--version"]), Launch::ShowVersion);
    assert_eq!(launch(&["-h"]), Launch::ShowUsage);
}

#[test]
fn opens_one_spec_or_none() {
    assert_eq!(launch(&[]), Launch::Open(None));
    assert_eq!(launch(&["a.yaml"]), Launch::Open(Some(PathBuf::from("a.yaml"))));
    assert_eq!(launch(&["--", "-a.yaml"]), Launch::Open(Some(PathBuf::from("-a.yaml"))));
}

#[test]
fn refuses_what_it_does_not_understand() {
    assert!(matches!(launch(&["--fast"]), Launch::Refuse(_)));
    assert!(matches!(launch(&["a.yaml", "b.yaml"]), Launch::Refuse(_)));
}
