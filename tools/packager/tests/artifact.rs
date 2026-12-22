use super::*;

#[test]
fn every_artifact_has_a_different_name() {
    let mut names: Vec<String> = Format::value_variants()
        .iter()
        .flat_map(|format| [Arch::X86_64, Arch::Aarch64].map(|arch| format.file_name("0.1.0", arch)))
        .collect();
    let total = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), total);
}

#[test]
fn names_carry_version_system_and_processor() {
    assert_eq!(
        Format::Deb.file_name("0.1.0", Arch::X86_64),
        "api-kitten-v0.1.0-linux-x86_64.deb"
    );
    assert_eq!(
        Format::Msi.file_name("0.1.0", Arch::Aarch64),
        "api-kitten-v0.1.0-windows-aarch64-setup.msi"
    );
}

#[test]
fn each_system_has_its_own_formats() {
    assert_eq!(Format::all_for(System::Linux).len(), 5);
    assert_eq!(Format::all_for(System::Macos).len(), 2);
    assert_eq!(Format::all_for(System::Windows).len(), 3);
}
