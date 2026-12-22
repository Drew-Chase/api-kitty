use std::time::Duration;

use gpui_kit::{AppContext, TestAppContext, base::Root};
use kitten_storage::ThemeChoice;

use super::editor::code_sizes;
use super::requests::parse_timeout;
use super::shortcuts::shortcut_text;
use super::{Page, SettingsDialog};
use crate::support::TestApp;

#[test]
fn a_timeout_has_to_be_a_positive_number_of_seconds() {
    assert_eq!(parse_timeout(" 30 "), Some(30));
    for wrong in ["", "0", "-1", "1.5", "soon", "86401"] {
        assert_eq!(parse_timeout(wrong), None, "{wrong}");
    }
}

#[test]
fn shortcuts_and_sizes_read_well() {
    assert_eq!(shortcut_text("ctrl-shift-s"), "Ctrl+Shift+S");
    assert_eq!(shortcut_text("ctrl-,"), "Ctrl+,");
    assert!(code_sizes(13).contains(&13));
    assert_eq!(code_sizes(32).last(), Some(&32));
}

#[gpui_kit::test]
fn changes_apply_at_once_and_zero_is_never_kept(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let state = app.state.clone();
    let mut opened = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let dialog = cx.new(|cx| SettingsDialog::new(state, window, cx));
        opened = Some(dialog.clone());
        Root::new(dialog, window, cx)
    });
    let dialog = opened.unwrap();
    for page in Page::ALL {
        dialog.update(cx, |dialog, cx| dialog.show_page(page, cx));
        cx.run_until_parked();
    }
    let timeout = dialog.read_with(cx, |dialog, _| dialog.timeout.clone());
    for typed in ["45", "0"] {
        timeout.update_in(cx, |input, window, cx| input.set_value(typed, window, cx));
        dialog.update(cx, |dialog, cx| dialog.keep_timeout(cx));
    }
    let options = app
        .state
        .settings
        .read_with(cx, |settings, _| settings.request_options());
    assert_eq!(options.timeout, Duration::from_secs(45));
    assert!(dialog.read_with(cx, |dialog, _| dialog.timeout_error));

    dialog.update(cx, |dialog, cx| dialog.follow_system(false, cx));
    let theme = app.state.settings.read_with(cx, |settings, _| settings.current().theme);
    assert_ne!(theme, ThemeChoice::System);
}
