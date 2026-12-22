use gpui_kit::{Keystroke, TestAppContext};

use super::{NewSpec, SendRequest, all, register};
use crate::support::{SPEC, TestApp, get_cat};

#[test]
fn every_shortcut_is_valid_and_used_once() {
    let shortcuts: Vec<String> = all().iter().filter_map(super::Command::keystroke).collect();
    for (index, shortcut) in shortcuts.iter().enumerate() {
        assert!(Keystroke::parse(shortcut.clone().leak()).is_ok(), "{shortcut}");
        assert!(
            !shortcuts[..index].iter().any(|earlier| earlier == shortcut),
            "{shortcut} is used twice"
        );
    }
}

#[gpui_kit::test]
fn commands_reach_the_workspace_and_the_active_document(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    cx.update(register);
    cx.update(|cx| cx.dispatch_action(&NewSpec));
    cx.run_until_parked();
    assert_eq!(
        app.active(cx)
            .read_with(cx, |document, _| document.outline().title.clone()),
        "New API"
    );

    let document = app.open_text(SPEC, cx);
    document.update(cx, |document, cx| document.open_operation(get_cat(), cx));
    cx.run_until_parked();
    cx.update(|cx| cx.dispatch_action(&SendRequest));
    let session = document.read_with(cx, |document, _| document.active_session().cloned().unwrap());
    assert!(session.read_with(cx, |session, _| session.is_sending()));
}

#[test]
fn shortcuts_are_written_the_way_the_system_does() {
    let (send, cancel) = if cfg!(target_os = "macos") {
        ("\u{2318}\u{23ce}", "\u{21e7}\u{238b}")
    } else {
        ("Ctrl+Enter", "Shift+Esc")
    };
    assert_eq!(super::shortcut_text(&SendRequest).as_deref(), Some(send));
    assert_eq!(super::shortcut_text(&super::CancelRequest).as_deref(), Some(cancel));
}
