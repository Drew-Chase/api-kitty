use gpui_kit::{AppContext, Entity, TestAppContext};

use super::DocsPanel;
use super::blocks::Block;
use crate::state::View;
use crate::support::{SPEC, TestApp, book_visit, get_cat};

fn panel(app: &TestApp, cx: &mut TestAppContext) -> Entity<DocsPanel> {
    let state = app.state.clone();
    let mut built = None;
    cx.add_window(|window, cx| {
        let panel = cx.new(|cx| DocsPanel::new(state, window, cx));
        built = Some(panel.clone());
        gpui_kit::base::Root::new(panel, window, cx)
    });
    cx.run_until_parked();
    built.expect("the window was built")
}

fn title_path(panel: &Entity<DocsPanel>, cx: &mut TestAppContext) -> Option<String> {
    panel.read_with(cx, |panel, _| match panel.blocks.first() {
        Some(Block::Title { path, .. }) => Some(path.clone()),
        _ => None,
    })
}

#[gpui_kit::test]
fn follows_the_active_endpoint_and_spec(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let docs = panel(&app, cx);
    assert_eq!(title_path(&docs, cx), None);
    let document = app.open_text(SPEC, cx);
    document.update(cx, |document, cx| document.open_operation(get_cat(), cx));
    cx.run_until_parked();
    assert_eq!(title_path(&docs, cx).as_deref(), Some("/cats/{catId}"));
    document.update(cx, |document, cx| document.open_operation(book_visit(), cx));
    cx.run_until_parked();
    assert_eq!(title_path(&docs, cx).as_deref(), Some("/visits"));
    let other = app.write("other.yaml", SPEC);
    app.open(&other, cx);
    assert_eq!(title_path(&docs, cx), None);
    document.update(cx, |document, cx| document.open_operation(get_cat(), cx));
    cx.run_until_parked();
    assert_eq!(title_path(&docs, cx), None);
}

#[gpui_kit::test]
fn a_schema_link_selects_the_schema_and_shows_it(cx: &mut TestAppContext) {
    let app = TestApp::start(cx);
    let document = app.open_text(SPEC, cx);
    document.update(cx, |document, cx| document.open_operation(get_cat(), cx));
    let docs = panel(&app, cx);
    docs.update(cx, |docs, cx| docs.open_schema("Cat".into(), cx));
    cx.run_until_parked();
    let selected = document.read_with(cx, |document, _| document.selected_schema().map(str::to_owned));
    assert_eq!(selected.as_deref(), Some("Cat"));
    let view = app.state.workspace.read_with(cx, |workspace, _| workspace.view());
    assert_eq!(view, View::Schemas);
}
