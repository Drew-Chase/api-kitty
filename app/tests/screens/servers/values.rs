use gpui_kit::TestAppContext;

use super::{servers_active_first, value_rows};
use crate::support::{SPEC, TestApp};

#[gpui_kit::test]
fn the_active_server_comes_first_for_every_scheme(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    document.update(cx, |document, cx| {
        document.choose_server("https://{region}.whisker.example/v1", cx);
    });
    let titles: Vec<_> = document.read_with(cx, |document, _| {
        let rows = value_rows(
            &document.outline().security_schemes,
            &servers_active_first(document),
            100,
        );
        rows.iter().map(|row| row.accessible_label()).collect()
    });
    assert_eq!(titles.len(), 8);
    assert_eq!(titles[0], "cafeToken for Staging");
    assert_eq!(titles[1], "cafeToken for Local");
    assert_eq!(titles[2], "cafeLogin username for Staging");
}
