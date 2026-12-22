use super::{Logo, Mascot};
use crate::theme::Appearance;

#[test]
fn every_state_is_drawn_in_both_themes() {
    for appearance in [Appearance::Dark, Appearance::Light] {
        assert!(!Logo::sprite(appearance).is_blank());
        for state in Mascot::ALL {
            assert!(!state.sprite(appearance).is_blank(), "{} is blank", state.name());
        }
    }
}

#[test]
fn the_status_picks_the_mood() {
    assert_eq!(Mascot::for_status(204), Mascot::Success);
    assert_eq!(Mascot::for_status(404), Mascot::Client);
    assert_eq!(Mascot::for_status(503), Mascot::Server);
}
