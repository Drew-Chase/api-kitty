use gpui_kit::TestAppContext;

use super::*;
use crate::support::{SPEC, TestApp};

#[gpui_kit::test]
fn the_choices_are_the_servers_and_a_custom_address(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let choices = document.read_with(cx, |document, _| Choices::of(document));
    assert_eq!(choices.labels, ["Local", "Staging"]);
    assert_eq!(choices.selected, Some(0));
    document.update(cx, |document, cx| document.use_custom_server("http://localhost:9", cx));
    let choices = document.read_with(cx, |document, _| Choices::of(document));
    assert_eq!(choices.labels[2], "Custom: http://localhost:9");
    assert_eq!(choices.selected, Some(2));
}

#[test]
fn servers_with_the_same_name_show_their_address() {
    let server = |address: &str| ActiveServer {
        template: address.to_owned(),
        address: address.to_owned(),
        label: "Local".to_owned(),
        is_custom: false,
    };
    let shown = labels(&[server("http://a"), server("http://b")]);
    assert_eq!(shown, ["Local (http://a)", "Local (http://b)"]);
}
