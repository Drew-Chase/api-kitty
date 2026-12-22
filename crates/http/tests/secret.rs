use super::*;

#[test]
fn a_secret_never_prints_itself() {
    let secret = Secret::from("opensesame");

    assert_eq!(format!("{secret} {secret:?}"), "[hidden] [hidden]");
    assert_eq!(secret.expose(), "opensesame");
}
