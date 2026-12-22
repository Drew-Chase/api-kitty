use std::time::Duration;

use gpui_kit::TestAppContext;

use super::{forget, reachable_rows};
use crate::support::{SPEC, TestApp, wait};

#[gpui_kit::test]
fn forgetting_covers_every_address_the_spec_can_reach(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    document.update(cx, |document, cx| {
        document.use_custom_server("http://localhost:9", cx);
        document.choose_server("http://localhost:1", cx);
    });
    let slots: Vec<_> = document.read_with(cx, |document, _| {
        reachable_rows(document).into_iter().map(|row| row.slot).collect()
    });
    for server in ["https://us.whisker.example/v1", "http://localhost:9"] {
        assert!(slots.iter().any(|slot| slot.server == server));
    }

    let vault = document.read_with(cx, |document, _| document.vault().clone());
    vault.update(cx, |vault, cx| {
        for slot in slots {
            vault.set(slot, "hunter2", cx);
        }
    });
    wait(Duration::from_millis(500), cx);
    assert!(!app.store.values().is_empty());
    cx.update(|cx| forget(&document, cx));
    cx.run_until_parked();
    assert!(app.store.values().is_empty());
}
