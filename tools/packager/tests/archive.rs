use std::io::Read;

use flate2::read::GzDecoder;

use super::*;

#[test]
fn a_tarball_holds_an_executable_program_inside_its_folder() {
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("api-kitten");
    let license = folder.path().join("LICENSE");
    fs::write(&program, "binary").unwrap();
    fs::write(&license, "MIT").unwrap();
    let out = folder.path().join("out.tar.gz");

    tar_gz(
        &out,
        "api-kitten-v1.0.0",
        &[Entry::program(&program), Entry::file(&license)],
    )
    .unwrap();

    let mut archive = tar::Archive::new(GzDecoder::new(File::open(out).unwrap()));
    let found: Vec<(String, u32)> = archive
        .entries()
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (
                entry.path().unwrap().display().to_string(),
                entry.header().mode().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            ("api-kitten-v1.0.0/api-kitten".to_owned(), 0o755),
            ("api-kitten-v1.0.0/LICENSE".to_owned(), 0o644)
        ]
    );
}

#[test]
fn a_zip_holds_each_file_inside_its_folder() {
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("api-kitten.exe");
    fs::write(&program, "binary").unwrap();
    let out = folder.path().join("out.zip");

    zip(&out, "api-kitten-v1.0.0", &[Entry::program(&program)]).unwrap();

    let mut archive = zip::ZipArchive::new(File::open(out).unwrap()).unwrap();
    let mut content = String::new();
    archive
        .by_name("api-kitten-v1.0.0/api-kitten.exe")
        .unwrap()
        .read_to_string(&mut content)
        .unwrap();
    assert_eq!(content, "binary");
}
