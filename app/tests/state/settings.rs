use std::time::Duration;

use gpui_kit::TestAppContext;
use kitten_storage::ThemeChoice;
use kitten_ui::theme::{Appearance, Theme};

use super::SettingsEvent;
use crate::support::{TestApp, record_events};

#[gpui_kit::test]
fn changes_are_applied_saved_and_restored(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let events = record_events::<_, SettingsEvent>(&app.state.settings, cx);
    app.state.settings.update(cx, |settings, cx| {
        settings.update(|settings| settings.theme = ThemeChoice::Light, cx);
        settings.update(|settings| settings.theme = ThemeChoice::Light, cx);
    });
    cx.run_until_parked();
    assert_eq!(*events.borrow(), [SettingsEvent::Changed]);
    assert_eq!(cx.update(|cx| Theme::global(cx).appearance), Appearance::Light);

    let app = app.restart(cx);
    let theme = app.state.settings.read_with(cx, |settings, _| settings.current().theme);
    assert_eq!(theme, ThemeChoice::Light);
}

#[gpui_kit::test]
fn a_timeout_of_zero_is_raised(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let options = app.state.settings.update(cx, |settings, cx| {
        settings.update(|settings| settings.request_timeout_seconds = 0, cx);
        settings.request_options()
    });
    assert_eq!(options.timeout, Duration::from_secs(1));
}
