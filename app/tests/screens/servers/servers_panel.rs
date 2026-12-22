use gpui_kit::{AppContext, TestAppContext, base::Root};

use super::{ServersPanel, is_web_address};
use crate::screens::servers::server_dialog::ServerDialog;
use crate::support::{SPEC, TestApp};

#[test]
fn custom_servers_need_a_full_web_address() {
    assert!(is_web_address("http://localhost:3000"));
    assert!(is_web_address("https://api.example.com/v1"));
    assert!(!is_web_address("localhost:3000"));
    assert!(!is_web_address("ftp://example.com"));
    assert!(!is_web_address(""));
}

#[gpui_kit::test]
fn saving_the_chosen_server_under_a_new_address_keeps_it_chosen(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    let staging = "https://{region}.whisker.example/v1";
    document.update(cx, |document, cx| document.choose_server(staging, cx));
    let state = app.state.clone();
    let (_, cx) = cx.add_window_view(|window, cx| {
        let panel = cx.new(|cx| ServersPanel::new(state, window, cx));
        Root::new(panel, window, cx)
    });
    let dialog = cx.update(|window, cx| cx.new(|cx| ServerDialog::new(document.clone(), Some(1), window, cx)));
    let url = dialog.read_with(cx, |dialog, _| dialog.url.clone());
    url.update_in(cx, |url, window, cx| {
        url.set_value("https://{region}.cats.example", window, cx);
    });
    dialog.update(cx, |dialog, cx| dialog.save(cx));
    cx.run_until_parked();
    document.read_with(cx, |document, _| {
        let active = document.active_server().unwrap();
        assert_eq!(active.template, "https://{region}.cats.example");
        assert_eq!(
            document.spec().text(),
            SPEC.replace("whisker.example/v1", "cats.example")
        );
    });
}
