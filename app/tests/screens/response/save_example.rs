use super::*;

#[test]
fn the_message_says_when_secrets_were_hidden() {
    assert!(!saved_message("a", false).contains("replaced"));
    assert!(saved_message("a", true).contains("Secret values were replaced"));
}
