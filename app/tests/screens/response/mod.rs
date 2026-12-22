use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;

use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext, base::Root};
use kitten_contract::CheckOutcome;

use super::wording::failure_text;
use super::{Part, ResponsePanel};
use crate::response::{FailureKind, ResponseBody};
use crate::state::{Exchange, OpenDocument, OperationKey};
use crate::support::{MockServer, Reply, SPEC, TestApp, book_visit, get_cat, record_events, wait_until};

struct Panel {
    panel: Entity<ResponsePanel>,
    window: AnyWindowHandle,
}

fn panel(app: &TestApp, cx: &mut TestAppContext) -> Panel {
    let state = app.state.clone();
    let mut built = None;
    let window = cx.add_window(|window, cx| {
        let panel = cx.new(|cx| ResponsePanel::new(state, window, cx));
        built = Some(panel.clone());
        Root::new(panel, window, cx)
    });
    cx.run_until_parked();
    Panel {
        panel: built.expect("the window was built"),
        window: window.into(),
    }
}

impl Panel {
    fn click(&self, id: &'static str, cx: &mut TestAppContext) {
        cx.update_window(self.window, |_, window, cx| {
            window.render_frame(cx);
            window.click(id, cx);
        })
        .unwrap();
        cx.run_until_parked();
    }

    fn has(&self, id: &'static str, cx: &mut TestAppContext) -> bool {
        cx.update_window(self.window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(id).is_some()
        })
        .unwrap()
    }

    fn failure(&self, cx: &mut TestAppContext) -> (FailureKind, super::wording::FailureText) {
        self.panel.read_with(cx, |panel, cx| {
            let session = panel.session.as_ref().expect("a request is shown").read(cx);
            match session.exchange() {
                Exchange::Failed(failure) => (failure.kind, failure_text(failure)),
                _ => panic!("a failure is expected"),
            }
        })
    }

    fn wait_for_answer(&self, cx: &mut TestAppContext) {
        wait_until(cx, |cx| {
            self.panel
                .read_with(cx, |panel, cx| !panel.is_sending(cx) && panel.answer.is_some())
        });
    }

    fn wait_for_end(&self, cx: &mut TestAppContext) {
        wait_until(cx, |cx| self.panel.read_with(cx, |panel, cx| !panel.is_sending(cx)));
    }

    fn spec_line(&self, cx: &mut TestAppContext) -> Option<(String, bool)> {
        self.panel.read_with(cx, |panel, _| {
            let line = panel.answer.as_ref()?.spec_line.clone()?;
            Some((line.text, line.is_described))
        })
    }
}

fn open(app: &TestApp, url: &str, cx: &mut TestAppContext) -> Entity<OpenDocument> {
    app.open_text(&SPEC.replace("http://localhost:1", url), cx)
}

fn choose(document: &Entity<OpenDocument>, key: OperationKey, cx: &mut TestAppContext) {
    document.update(cx, |document, cx| document.open_operation(key, cx));
    cx.run_until_parked();
}

fn send(document: &Entity<OpenDocument>, key: &OperationKey, cx: &mut TestAppContext) {
    document.update(cx, |document, cx| document.send(key, cx));
    cx.run_until_parked();
}

fn raw_server(response: &'static [u8]) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _ = stream.read(&mut [0; 4096]);
        let _ = stream.write_all(response);
    });
    url
}

#[gpui_kit::test]
fn shows_nothing_to_send_until_an_endpoint_is_open(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let shown = panel(&app, cx);
    assert!(shown.panel.read_with(cx, |panel, _| panel.session.is_none()));
    let document = app.open_text(SPEC, cx);
    cx.run_until_parked();
    choose(&document, get_cat(), cx);
    shown.panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.key(cx), Some(get_cat()));
        assert!(!panel.is_sending(cx) && !panel.is_gone(cx) && panel.answer.is_none());
    });
}

#[gpui_kit::test]
fn sending_can_be_cancelled_and_tried_again(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Hang, Reply::Json(200, "{}")]);
    let app = TestApp::start(cx);
    let document = open(&app, &server.url, cx);
    choose(&document, get_cat(), cx);
    let shown = panel(&app, cx);
    send(&document, &get_cat(), cx);
    assert!(shown.panel.read_with(cx, |panel, _| panel.ticker.is_some()));
    wait_until(cx, |_| server.requests.try_recv().is_ok());
    shown.click("cancel", cx);
    let (kind, text) = shown.failure(cx);
    assert_eq!((kind, text.title), (FailureKind::Cancelled, "Request cancelled"));
    assert!(shown.panel.read_with(cx, |panel, _| panel.ticker.is_none()));
    shown.click("try-again", cx);
    shown.wait_for_answer(cx);
}

#[gpui_kit::test]
fn a_described_success_needs_no_note_and_can_be_copied(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Json(200, "{\"name\":\"Mochi\"}")]);
    let app = TestApp::start(cx);
    let document = open(&app, &server.url, cx);
    choose(&document, get_cat(), cx);
    let shown = panel(&app, cx);
    send(&document, &get_cat(), cx);
    shown.wait_for_answer(cx);
    assert_eq!(shown.spec_line(cx), None);
    shown.click("copy-body", cx);
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("{\n  \"name\": \"Mochi\"\n}"));
    shown.panel.read_with(cx, |panel, _| {
        let summary = panel.answer.as_ref().unwrap();
        assert!(summary.can_save_example());
        assert!(summary.header_count() > 0 && summary.headers_text().contains("content-type: application/json"));
        assert!(
            summary
                .checks()
                .iter()
                .all(|check| check.outcome == CheckOutcome::Passed)
        );
    });
}

#[gpui_kit::test]
fn a_described_error_and_an_undescribed_one_read_differently(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Json(409, "{}"), Reply::Json(500, "{}")]);
    let spec = SPEC.replace(
        "        '201':\n          description: Booked\n",
        "        '201':\n          description: Booked\n        '409':\n          description: That cat is napping\n",
    );
    let app = TestApp::start(cx);
    let document = app.open_text(&spec.replace("http://localhost:1", &server.url), cx);
    choose(&document, book_visit(), cx);
    let shown = panel(&app, cx);
    send(&document, &book_visit(), cx);
    shown.wait_for_answer(cx);
    let described = shown.spec_line(cx).unwrap();
    assert_eq!(
        described.0,
        "Described in the spec: \u{201c}That cat is napping\u{201d}"
    );
    assert!(described.1);
    assert!(!shown.has("save-example", cx));
    send(&document, &book_visit(), cx);
    wait_until(cx, |cx| {
        shown.panel.read_with(cx, |panel, _| {
            panel.answer.as_ref().is_some_and(|answer| answer.status() == 500)
        })
    });
    let undescribed = shown.spec_line(cx).unwrap();
    assert_eq!(
        undescribed.0,
        "The spec doesn't describe a 500 response for this operation."
    );
    assert!(!undescribed.1);
}

#[gpui_kit::test]
fn a_server_that_is_down_says_where_and_offers_another_server(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = open(&app, "http://127.0.0.1:1", cx);
    choose(&document, get_cat(), cx);
    let shown = panel(&app, cx);
    send(&document, &get_cat(), cx);
    shown.wait_for_end(cx);
    let (kind, text) = shown.failure(cx);
    assert_eq!(kind, FailureKind::NoConnection);
    assert_eq!(
        text.message,
        "Nothing answered at 127.0.0.1:1. Check that the server is running, or choose another server."
    );
    shown.click("change-server", cx);
    let view = app.state.workspace.read_with(cx, |workspace, _| workspace.view());
    assert_eq!(view, crate::state::View::Servers);
}

#[gpui_kit::test]
fn a_slow_server_times_out_with_a_way_forward(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Hang]);
    let app = TestApp::start(cx);
    app.state.settings.update(cx, |settings, cx| {
        settings.update(|settings| settings.request_timeout_seconds = 1, cx);
    });
    let document = open(&app, &server.url, cx);
    choose(&document, get_cat(), cx);
    let shown = panel(&app, cx);
    send(&document, &get_cat(), cx);
    shown.wait_for_end(cx);
    let (kind, text) = shown.failure(cx);
    assert_eq!((kind, text.title), (FailureKind::TimedOut, "That took too long"));
    assert!(shown.has("open-settings", cx));
}

#[gpui_kit::test]
fn a_request_that_could_not_be_sent_explains_why(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = open(&app, "/v1", cx);
    choose(&document, get_cat(), cx);
    let shown = panel(&app, cx);
    send(&document, &get_cat(), cx);
    shown.wait_for_end(cx);
    let (kind, text) = shown.failure(cx);
    assert_eq!((kind, text.title), (FailureKind::NotSent, "The request wasn't sent"));
    assert!(text.message.contains("/v1"));
}

#[gpui_kit::test]
fn empty_and_binary_bodies_have_nothing_to_copy(cx: &mut TestAppContext) {
    let empty = raw_server(b"HTTP/1.1 204 No Content\r\nconnection: close\r\n\r\n");
    let app = TestApp::start(cx);
    let document = open(&app, &empty, cx);
    choose(&document, get_cat(), cx);
    let shown = panel(&app, cx);
    send(&document, &get_cat(), cx);
    shown.wait_for_answer(cx);
    shown.panel.read_with(cx, |panel, _| {
        let summary = panel.answer.as_ref().unwrap();
        assert!(matches!(summary.answer().body, ResponseBody::Empty) && !summary.can_save_example());
    });

    let binary = raw_server(b"HTTP/1.1 200 OK\r\ncontent-length: 3\r\nconnection: close\r\n\r\n\x00\xff\x00");
    document.update(cx, |document, cx| document.use_custom_server(binary, cx));
    send(&document, &get_cat(), cx);
    wait_until(cx, |cx| {
        shown.panel.read_with(cx, |panel, _| {
            panel.answer.as_ref().is_some_and(|answer| answer.status() == 200)
        })
    });
    shown.panel.read_with(cx, |panel, _| {
        let summary = panel.answer.as_ref().unwrap();
        assert!(matches!(summary.answer().body, ResponseBody::Binary) && summary.body_text().is_none());
    });
}

#[gpui_kit::test]
fn the_body_is_shared_with_the_view_without_copying(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Json(200, "{\"a\":1}")]);
    let app = TestApp::start(cx);
    let document = open(&app, &server.url, cx);
    choose(&document, get_cat(), cx);
    let shown = panel(&app, cx);
    send(&document, &get_cat(), cx);
    shown.wait_for_answer(cx);
    shown.panel.read_with(cx, |panel, cx| {
        let shared = panel.answer.as_ref().unwrap().body_text().unwrap();
        assert!(std::ptr::eq(panel.body.read(cx).document(), Arc::as_ptr(&shared)));
    });
}

#[gpui_kit::test]
fn follows_the_endpoint_and_the_spec_that_are_shown(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Json(200, "{}")]);
    let app = TestApp::start(cx);
    let document = open(&app, &server.url, cx);
    choose(&document, get_cat(), cx);
    let shown = panel(&app, cx);
    send(&document, &get_cat(), cx);
    shown.wait_for_answer(cx);
    shown.panel.update(cx, |panel, _| panel.part = Part::Checks);
    choose(&document, book_visit(), cx);
    shown.panel.read_with(cx, |panel, cx| {
        assert_eq!(panel.key(cx), Some(book_visit()));
        assert!(panel.answer.is_none() && panel.part == Part::Body);
    });
    choose(&document, get_cat(), cx);
    assert!(shown.panel.read_with(cx, |panel, _| panel.answer.is_some()));

    let other = app.write("other.yaml", SPEC);
    let other = app.open(&other, cx);
    cx.run_until_parked();
    assert!(
        shown
            .panel
            .read_with(cx, |panel, _| panel.session.is_none() && panel.answer.is_none())
    );
    choose(&document, book_visit(), cx);
    assert!(shown.panel.read_with(cx, |panel, _| panel.session.is_none()));
    choose(&other, get_cat(), cx);
    assert_eq!(shown.panel.read_with(cx, |panel, cx| panel.key(cx)), Some(get_cat()));
}

#[gpui_kit::test]
fn a_removed_endpoint_is_called_out(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    choose(&document, book_visit(), cx);
    let shown = panel(&app, cx);
    document.update(cx, |document, cx| {
        document.remove(crate::support::at("/paths/~1visits"), cx)
    });
    wait_until(cx, |cx| shown.panel.read_with(cx, |panel, cx| panel.is_gone(cx)));
}

#[gpui_kit::test]
fn saving_an_example_keeps_errors_in_the_dialog_and_reports_hidden_secrets(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Json(201, "{\"token\":\"t0p-secret\"}")]);
    let app = TestApp::start(cx);
    let document = open(&app, &server.url, cx);
    let slot = document.read_with(cx, |document, _| {
        document.needed_credentials(&book_visit(), 0).remove(0)
    });
    let vault = document.read_with(cx, |document, _| document.vault().clone());
    vault.update(cx, |vault, cx| vault.set(slot, "t0p-secret", cx));
    choose(&document, book_visit(), cx);
    let shown = panel(&app, cx);
    send(&document, &book_visit(), cx);
    shown.wait_for_answer(cx);
    let notices = record_events::<_, crate::state::WorkspaceEvent>(&app.state.workspace, cx);

    shown.click("save-example", cx);
    assert!(shown.has("confirm-example", cx));
    shown.click("confirm-example", cx);
    wait_until(cx, |cx| {
        shown.panel.read_with(cx, |panel, _| panel.dialog_error().is_some())
    });
    assert_eq!(
        shown.panel.read_with(cx, |panel, _| panel.dialog_error()).as_deref(),
        Some("Give the example a name.")
    );

    cx.update_window(shown.window, |_, window, cx| {
        window.render_frame(cx);
        let name = shown.panel.read(cx).dialog_name().expect("the dialog is open");
        name.update(cx, |name, cx| name.set_value("booked", window, cx));
    })
    .unwrap();
    shown.click("confirm-example", cx);
    wait_until(cx, |cx| {
        shown.panel.read_with(cx, |panel, _| panel.save_example.is_none())
    });
    wait_until(cx, |cx| {
        document.read_with(cx, |document, _| document.spec().text().contains("booked"))
    });
    let text = document.read_with(cx, |document, _| document.spec().text().to_owned());
    assert!(!text.contains("t0p-secret"));
    let said_hidden = notices.borrow().iter().any(|event| match event {
        crate::state::WorkspaceEvent::Notice(notice) => notice.message.contains("replaced with"),
        _ => false,
    });
    assert!(said_hidden);
}
