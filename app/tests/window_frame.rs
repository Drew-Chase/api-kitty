use super::{Platform, WindowFrame, needs_app_buttons, shares_bar_with_traffic_lights};

#[test]
fn the_app_draws_the_buttons_unless_the_system_does() {
    assert!(needs_app_buttons(Platform::Windows, false, true));
    assert!(!needs_app_buttons(Platform::Windows, true, true));
    for is_drawn_by_system in [false, true] {
        assert!(needs_app_buttons(Platform::Linux, false, is_drawn_by_system));
        assert!(!needs_app_buttons(Platform::MacOs, false, is_drawn_by_system));
    }
}

#[test]
fn a_linux_system_without_a_frame_of_its_own_still_gets_buttons() {
    assert!(needs_app_buttons(Platform::Linux, true, false));
    assert!(!needs_app_buttons(Platform::Linux, true, true));
}

#[test]
fn the_title_bar_leaves_room_for_traffic_lights_only_while_they_are_in_it() {
    assert!(shares_bar_with_traffic_lights(Platform::MacOs, false, false));
    assert!(!shares_bar_with_traffic_lights(Platform::MacOs, false, true));
    assert!(!shares_bar_with_traffic_lights(Platform::MacOs, true, false));
    assert!(!shares_bar_with_traffic_lights(Platform::Linux, false, false));
}

#[test]
fn the_frame_of_an_open_window_changes_only_where_the_system_allows_it() {
    let mut frame = WindowFrame::of_new_window(false);
    assert!(!frame.change(false));
    assert_eq!(frame.change(true), super::CHANGES_WHILE_OPEN);
}
