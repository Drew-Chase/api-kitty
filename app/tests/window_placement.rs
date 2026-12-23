use std::sync::Arc;

use gpui_kit::{AppContext, Empty, TestAppContext, VisualTestContext};
use kitten_storage::{SessionStore, Storage};

use super::*;
use crate::support::{TestApp, wait, wait_until};

fn placement(state: WindowState, x: f32, width: f32, cx: &TestAppContext) -> WindowPlacement {
    WindowPlacement {
        state,
        x,
        y: 50.,
        width,
        height: 700.,
        display: cx.read(|cx| cx.primary_display().unwrap().uuid().ok()),
    }
}

fn opening(saved: Option<WindowPlacement>, cx: &TestAppContext) -> WindowBounds {
    cx.read(|cx| Opening::new(saved, cx).bounds)
}

fn area(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
    Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
}

fn saved_window(app: &TestApp) -> Option<WindowPlacement> {
    let storage = Storage::open_at(app.path("data"), Arc::new(SessionStore::new())).unwrap();
    storage.window()
}

#[gpui_kit::test]
fn the_first_window_is_1280_by_720_in_the_middle(cx: &mut TestAppContext) {
    assert_eq!(opening(None, cx), WindowBounds::Windowed(area(320., 180., 1280., 720.)));
}

#[gpui_kit::test]
fn a_window_opens_where_it_was(cx: &mut TestAppContext) {
    let saved = placement(WindowState::Normal, 100., 800., cx);
    assert_eq!(
        opening(Some(saved), cx),
        WindowBounds::Windowed(area(100., 50., 800., 700.))
    );
}

#[gpui_kit::test]
fn a_maximized_window_keeps_the_size_it_returns_to(cx: &mut TestAppContext) {
    let saved = placement(WindowState::Maximized, 100., 1000., cx);
    assert_eq!(
        opening(Some(saved), cx),
        WindowBounds::Maximized(area(100., 50., 1000., 700.))
    );
}

#[gpui_kit::test]
fn a_window_outside_its_display_moves_to_the_middle(cx: &mut TestAppContext) {
    let saved = placement(WindowState::Normal, 5000., 1000., cx);
    assert_eq!(
        opening(Some(saved), cx),
        WindowBounds::Windowed(area(460., 190., 1000., 700.))
    );
}

#[gpui_kit::test]
fn a_window_from_a_missing_display_moves_to_the_main_one(cx: &mut TestAppContext) {
    let saved = WindowPlacement {
        display: None,
        ..placement(WindowState::Maximized, 100., 1000., cx)
    };
    assert_eq!(
        opening(Some(saved), cx),
        WindowBounds::Maximized(area(460., 190., 1000., 700.))
    );
}

#[gpui_kit::test]
fn a_size_that_does_not_fit_is_corrected(cx: &mut TestAppContext) {
    let huge = placement(WindowState::Normal, 0., 9000., cx);
    assert_eq!(opening(Some(huge), cx).get_bounds().size.width, px(1920.));
    let tiny = placement(WindowState::Normal, 0., 1., cx);
    assert_eq!(opening(Some(tiny), cx).get_bounds().size.width, MIN_SIZE.width);
}

#[gpui_kit::test]
fn a_resized_window_is_saved_once_it_settles(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let state = app.state.clone();
    let window = cx.add_window(|_, _| Empty);
    let _keeper = window
        .update(cx, |_, window, cx| cx.new(|cx| WindowKeeper::new(state, window, cx)))
        .unwrap();
    VisualTestContext::from_window(window.into(), cx).simulate_resize(size(px(900.), px(650.)));
    cx.run_until_parked();
    assert_eq!(saved_window(&app), None);

    wait(SAVE_DELAY, cx);
    wait_until(cx, |_| saved_window(&app).is_some());

    let saved = saved_window(&app).unwrap();
    assert_eq!((saved.width, saved.height), (900., 650.));
    assert_eq!(saved.state, WindowState::Normal);
}
