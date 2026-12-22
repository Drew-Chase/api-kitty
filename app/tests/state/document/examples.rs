use gpui_kit::TestAppContext;

use crate::response::ExampleError;
use crate::support::{MockServer, Reply, SPEC, TestApp, get_cat, wait_for_answer};

#[gpui_kit::test]
fn a_response_becomes_an_unsaved_edit(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Json(200, "{\"name\":\"Mochi\"}")]);
    let app = TestApp::start(cx);
    let document = app.open_text(&SPEC.replace("http://localhost:1", &server.url), cx);
    let too_early = document.update(cx, |document, cx| {
        document.save_response_as_example(&get_cat(), "mochi", cx)
    });
    assert!(matches!(
        cx.foreground_executor().block_test(too_early),
        Err(ExampleError::NoResponse)
    ));

    document.update(cx, |document, cx| document.send(&get_cat(), cx));
    let session = document.update(cx, |document, cx| document.session(&get_cat(), cx));
    crate::support::wait_until(cx, |cx| session.read_with(cx, |session, _| session.answer().is_some()));
    wait_for_answer(&session, cx);
    let saving = document.update(cx, |document, cx| {
        document.save_response_as_example(&get_cat(), "mochi", cx)
    });
    let saved = cx.foreground_executor().block_test(saving).unwrap();
    document.read_with(cx, |document, _| {
        assert!(document.is_dirty());
        assert_eq!(document.spec().get(&saved.pointer).unwrap()["value"]["name"], "Mochi");
    });
}
