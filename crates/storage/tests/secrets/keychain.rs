use super::*;

#[test]
fn errors_never_carry_the_secret() {
    let error = failure(Error::BadEncoding(b"hunter2".to_vec()));
    let text = format!("{error} {error:?}");
    assert!(!text.contains("hunter2"));
    assert!(!text.contains(&format!("{:?}", b"hunter2".to_vec())));
}
