use gpui_kit::TestAppContext;

use crate::support::{SPEC, TestApp};

const STAGING: &str = "https://{region}.whisker.example/v1";

#[gpui_kit::test]
fn secrets_belong_to_the_address_they_are_sent_to(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    document.update(cx, |document, cx| {
        assert_eq!(document.active_server().unwrap().label, "Local");
        document.choose_server(STAGING, cx);
        document.set_server_variable(STAGING, "region", "us", cx);
        assert_eq!(
            document.active_server().unwrap().secret_scope(),
            "https://us.whisker.example/v1"
        );
        assert_eq!(document.credential_slots().len(), 8);
        document.use_custom_server("http://localhost:9", cx);
        assert_eq!(document.credential_slots().len(), 12);
    });
}
