use super::{Atoms, buttons_in};
use crate::window_frame::SupportedButtons;

const ATOMS: Atoms = Atoms {
    _NET_SUPPORTED: 1,
    _NET_WM_ACTION_MINIMIZE: 2,
    _NET_WM_STATE_MAXIMIZED_HORZ: 3,
    _NET_WM_STATE_MAXIMIZED_VERT: 4,
};

#[test]
fn a_button_is_supported_when_the_window_manager_lists_it() {
    let buttons = |minimize, maximize| SupportedButtons { minimize, maximize };
    assert_eq!(buttons_in(&[2, 3, 4], &ATOMS), buttons(true, true));
    assert_eq!(buttons_in(&[3, 4, 9], &ATOMS), buttons(false, true));
    assert_eq!(buttons_in(&[2, 3], &ATOMS), buttons(true, false));
    assert_eq!(buttons_in(&[], &ATOMS), buttons(false, false));
}
