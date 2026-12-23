use gpui_kit::component::input::InputState;
use gpui_kit::{Entity, Focusable, TestAppContext, VisualTestContext};
use kitten_spec::ParameterLocation;
use kitten_ui::dock::PanelFace;

use super::fields::{FieldId, PairList, Side};
use super::{RequestPanel, RequestTab};
use crate::commands::{self, SendRequest};
use crate::request::{BodySource, CredentialField, FieldDraft};
use crate::state::{Exchange, OpenDocument, OperationKey, RequestSession};
use crate::support::{MockServer, Reply, SPEC, TestApp, at, book_visit, get_cat, wait_for_answer, wait_until};

struct Opened<'a> {
    app: TestApp,
    document: Entity<OpenDocument>,
    session: Entity<RequestSession>,
    panel: Entity<RequestPanel>,
    cx: &'a mut VisualTestContext,
}

fn open(key: OperationKey, cx: &mut TestAppContext) -> Opened<'_> {
    let app = TestApp::start(cx);
    cx.update(commands::register);
    let document = app.open_text(SPEC, cx);
    document.update(cx, |document, cx| document.open_operation(key.clone(), cx));
    let session = document.update(cx, |document, cx| document.session(&key, cx));
    let shown = document.clone();
    let (panel, cx) = cx.add_window_view(|window, cx| RequestPanel::new(shown, key, window, cx));
    cx.run_until_parked();
    Opened {
        app,
        document,
        session,
        panel,
        cx,
    }
}

fn cat_id() -> FieldId {
    FieldId::Parameter(ParameterLocation::Path, "catId".to_owned())
}

impl Opened<'_> {
    fn show(&mut self, tab: RequestTab) {
        self.panel
            .update_in(self.cx, |panel, window, cx| panel.show_tab(tab, window, cx));
        self.cx.run_until_parked();
    }

    fn input(&mut self, id: &FieldId) -> Entity<InputState> {
        self.panel
            .read_with(self.cx, |panel, _| panel.fields.input(id).cloned())
            .expect("the field is shown")
    }

    fn focus(&mut self, input: &Entity<InputState>) {
        input.update_in(self.cx, |input, window, cx| input.focus(window, cx));
        self.cx.run_until_parked();
    }

    fn type_into(&mut self, id: &FieldId, text: &str) {
        let input = self.input(id);
        self.focus(&input);
        input.update(self.cx, |input, cx| {
            let end = input.text().len();
            input.set_selected_range(end..end, cx);
        });
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    fn drafted(&mut self, id: &FieldId) -> Option<String> {
        self.session
            .read_with(self.cx, |session, _| id.read(session.draft().unwrap()))
    }

    fn text(&mut self, id: &FieldId) -> String {
        self.input(id).read_with(self.cx, |input, _| input.value().to_string())
    }
}

#[gpui_kit::test]
fn typing_and_the_draft_follow_each_other(cx: &mut TestAppContext) {
    let mut opened = open(get_cat(), cx);
    opened.type_into(&cat_id(), "_2");
    assert_eq!(opened.drafted(&cat_id()).as_deref(), Some("cat_mochi_2"));

    let session = opened.session.clone();
    session.update(opened.cx, |session, cx| {
        session.edit_draft(|draft| cat_id().write(draft, "cat_biscuit".to_owned()), cx);
    });
    opened.cx.run_until_parked();
    assert_eq!(opened.text(&cat_id()), "cat_biscuit");
    let address = opened
        .panel
        .read_with(opened.cx, |panel, cx| panel.address.read(cx).value());
    assert_eq!(address, "/cats/cat_biscuit");
}

#[gpui_kit::test]
fn an_edit_elsewhere_keeps_the_cursor_and_the_typed_text(cx: &mut TestAppContext) {
    let mut opened = open(get_cat(), cx);
    let input = opened.input(&cat_id());
    opened.focus(&input);
    input.update(opened.cx, |input, cx| input.set_selected_range(3..3, cx));
    opened.cx.simulate_input("X");
    opened.document.update(opened.cx, |document, cx| {
        document.set(at("/paths/~1cats~1{catId}/get/summary"), "Fetch a cat", cx);
    });
    opened.cx.run_until_parked();
    opened.cx.simulate_input("Y");
    assert_eq!(opened.drafted(&cat_id()).as_deref(), Some("catXY_mochi"));
    let title = opened.panel.read_with(opened.cx, |panel, cx| panel.title(cx));
    assert_eq!(title, "Fetch a cat");
}

#[gpui_kit::test]
fn extra_headers_keep_their_text_when_one_is_removed(cx: &mut TestAppContext) {
    let mut opened = open(get_cat(), cx);
    opened.show(RequestTab::Headers);
    opened.session.update(opened.cx, |session, cx| {
        session.edit_draft(
            |draft| draft.headers = vec![FieldDraft::new("X-One", "1"), FieldDraft::new("X-Two", "2")],
            cx,
        );
    });
    opened.cx.run_until_parked();
    opened.session.update(opened.cx, |session, cx| {
        session.edit_draft(|draft| drop(draft.headers.remove(0)), cx);
    });
    opened.cx.run_until_parked();
    assert_eq!(opened.text(&FieldId::Pair(PairList::Headers, 0, Side::Name)), "X-Two");
    opened.type_into(&FieldId::Pair(PairList::Headers, 0, Side::Value), "2");
    let value = opened.drafted(&FieldId::Pair(PairList::Headers, 0, Side::Value));
    assert_eq!(value.as_deref(), Some("22"));
}

#[gpui_kit::test]
fn a_missing_path_value_is_shown_instead_of_sending(cx: &mut TestAppContext) {
    let mut opened = open(get_cat(), cx);
    opened.session.update(opened.cx, |session, cx| {
        session.edit_draft(|draft| cat_id().write(draft, String::new()), cx);
    });
    opened.show(RequestTab::Auth);
    opened
        .panel
        .update_in(opened.cx, |panel, window, cx| panel.on_send(&SendRequest, window, cx));
    opened.cx.run_until_parked();
    assert!(
        opened
            .session
            .read_with(opened.cx, |session, _| matches!(session.exchange(), Exchange::Idle))
    );
    let input = opened.input(&cat_id());
    let is_focused = input.update_in(opened.cx, |input, window, cx| input.focus_handle(cx).is_focused(window));
    assert!(is_focused);
}

#[gpui_kit::test]
fn the_shortcut_sends_from_a_field_and_from_the_body(cx: &mut TestAppContext) {
    let server = MockServer::start(vec![Reply::Json(200, "{}"), Reply::Json(201, "{}")]);
    let mut opened = open(get_cat(), cx);
    opened.document.update(opened.cx, |document, cx| {
        document.use_custom_server(server.url.clone(), cx)
    });
    opened.type_into(&cat_id(), "_2");
    let keys = if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    };
    opened.cx.simulate_keystrokes(keys);
    wait_for_answer(&opened.session, opened.cx);
    assert!(server.requests.recv().unwrap().starts_with("GET /cats/cat_mochi_2 "));

    let (document, key) = (opened.document.clone(), book_visit());
    document.update(opened.cx, |document, cx| document.open_operation(key.clone(), cx));
    let session = document.update(opened.cx, |document, cx| document.session(&key, cx));
    let (panel, cx) = opened
        .cx
        .cx
        .add_window_view(|window, cx| RequestPanel::new(document, key, window, cx));
    cx.run_until_parked();
    let editor = panel.read_with(cx, |panel, _| panel.editor.as_ref().unwrap().state.clone());
    editor.update_in(cx, |editor, window, cx| editor.focus(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes(keys);
    wait_for_answer(&session, cx);
    let request = server.requests.recv().unwrap();
    assert!(request.starts_with("POST /visits "));
    assert!(request.contains("\"name\": \"Mochi\""), "{request}");
}

#[gpui_kit::test]
fn the_body_editor_follows_a_fill_and_typing_is_kept(cx: &mut TestAppContext) {
    let opened = open(book_visit(), cx);
    let editor = |cx: &mut VisualTestContext| {
        opened
            .panel
            .read_with(cx, |panel, _| panel.editor.as_ref().unwrap().state.clone())
    };
    let state = editor(opened.cx);
    state.update_in(opened.cx, |state, window, cx| {
        state.replace_all("{}", window, cx);
    });
    opened.cx.run_until_parked();
    let drafted = |cx: &mut VisualTestContext| {
        opened
            .session
            .read_with(cx, |session, _| session.draft().unwrap().body.text.clone())
    };
    assert_eq!(drafted(opened.cx), "{}");

    opened.document.update(opened.cx, |document, cx| {
        document.fill_body(&book_visit(), "application/json", BodySource::Schema, cx);
    });
    opened.cx.run_until_parked();
    let shown = editor(opened.cx).read_with(opened.cx, |state, _| state.value().to_string());
    assert!(shown.contains("Mochi"));
    assert_eq!(shown, drafted(opened.cx));
}

#[gpui_kit::test]
fn a_body_comes_back_when_its_type_is_chosen_again(cx: &mut TestAppContext) {
    let opened = open(book_visit(), cx);
    let choose = |wanted: Option<&str>, cx: &mut VisualTestContext| {
        let wanted = wanted.map(str::to_owned);
        opened
            .panel
            .update(cx, |panel, cx| panel.choose_content_type(wanted, cx));
        cx.run_until_parked();
        opened
            .session
            .read_with(cx, |session, _| session.draft().unwrap().body.clone())
    };
    opened.session.update(opened.cx, |session, cx| {
        session.edit_draft(|draft| draft.body.text = "typed".to_owned(), cx);
    });
    assert_eq!(choose(None, opened.cx).content_type, None);
    assert_eq!(choose(Some("application/json"), opened.cx).text, "typed");
}

#[gpui_kit::test]
fn credentials_belong_to_the_chosen_server(cx: &mut TestAppContext) {
    let mut opened = open(book_visit(), cx);
    opened.show(RequestTab::Auth);
    let slots = |opened: &mut Opened| opened.panel.update(opened.cx, |panel, cx| panel.credential_slots(cx));
    let local = slots(&mut opened).remove(0);
    assert_eq!(local.field, CredentialField::Token);
    let input = opened
        .panel
        .read_with(opened.cx, |panel, _| panel.credentials.input(&local).cloned())
        .unwrap();
    assert!(input.read_with(opened.cx, |input, _| input.presentation().is_masked()));
    opened.focus(&input);
    opened.cx.simulate_input("purr-secret");
    opened.cx.run_until_parked();
    let vault = opened
        .document
        .read_with(opened.cx, |document, _| document.vault().clone());
    let kept = vault.read_with(opened.cx, |vault, _| vault.get(&local).unwrap().expose().to_owned());
    assert_eq!(kept, "purr-secret");

    opened.document.update(opened.cx, |document, cx| {
        document.use_custom_server("http://localhost:9", cx)
    });
    opened.cx.run_until_parked();
    let other = slots(&mut opened).remove(0);
    let shown = opened.panel.read_with(opened.cx, |panel, cx| {
        assert!(panel.credentials.input(&local).is_none());
        panel.credentials.input(&other).unwrap().read(cx).value()
    });
    assert_eq!(shown, "");
    let store = opened.app.store.clone();
    wait_until(opened.cx, |cx| {
        cx.executor().advance_clock(std::time::Duration::from_secs(1));
        store.values() == ["purr-secret"]
    });
    assert!(!opened.app.stored_text().contains("purr-secret"));
}

#[gpui_kit::test]
fn values_survive_while_the_operation_is_gone(cx: &mut TestAppContext) {
    let mut opened = open(get_cat(), cx);
    opened.type_into(&cat_id(), "_2");
    opened.document.update(opened.cx, |document, cx| {
        document.remove(at("/paths/~1cats~1{catId}/get"), cx)
    });
    opened.cx.run_until_parked();
    let title = opened.panel.read_with(opened.cx, |panel, cx| panel.title(cx));
    assert_eq!(title, "/cats/{catId}");

    opened.document.update(opened.cx, |document, cx| document.undo(cx));
    opened.cx.run_until_parked();
    assert_eq!(opened.text(&cat_id()), "cat_mochi_2");
}

#[gpui_kit::test]
fn copying_as_curl_leaves_the_secret_out(cx: &mut TestAppContext) {
    let mut opened = open(book_visit(), cx);
    opened.show(RequestTab::Auth);
    let slot = opened
        .panel
        .update(opened.cx, |panel, cx| panel.credential_slots(cx).remove(0));
    let vault = opened
        .document
        .read_with(opened.cx, |document, _| document.vault().clone());
    vault.update(opened.cx, |vault, cx| vault.set(slot, "purr-secret", cx));
    opened.panel.update(opened.cx, |panel, cx| panel.copy_as_curl(cx));
    opened.cx.run_until_parked();
    let copied = opened.cx.read_from_clipboard().and_then(|item| item.text()).unwrap();
    assert!(copied.starts_with("curl "));
    assert!(!copied.contains("purr-secret"));
}

#[gpui_kit::test]
fn a_shorter_value_with_wide_characters_keeps_the_cursor_valid(cx: &mut TestAppContext) {
    let mut opened = open(get_cat(), cx);
    opened.show(RequestTab::Params);
    let input = opened.input(&cat_id());
    opened.focus(&input);
    opened.cx.simulate_input("abcd");
    opened.session.update(opened.cx, |session, cx| {
        session.edit_draft(|draft| cat_id().write(draft, "\u{1f431}\u{1f431}".to_owned()), cx);
    });
    opened.cx.run_until_parked();
    opened.cx.simulate_input("!");
    let text = input.read_with(opened.cx, |input, _| input.value().to_string());
    assert_eq!(text.matches('\u{1f431}').count(), 2);
    assert!(text.contains('!'));
}

#[gpui_kit::test]
fn a_chosen_file_and_an_unsaved_operation_are_shown(cx: &mut TestAppContext) {
    let opened = open(book_visit(), cx);
    let path = std::path::PathBuf::from("photo.png");
    *opened.app.picker.answer.borrow_mut() = Some(path.clone());
    opened
        .panel
        .update(opened.cx, |panel, cx| panel.choose_file(FieldId::BodyFile, cx));
    opened.cx.run_until_parked();
    let file = opened
        .session
        .read_with(opened.cx, |session, _| session.draft().unwrap().body.file.clone());
    assert_eq!(file, Some(path));

    let is_dirty = |panel: &RequestPanel, cx: &gpui_kit::App| panel.is_dirty(cx);
    assert!(!opened.panel.read_with(opened.cx, is_dirty));
    opened.document.update(opened.cx, |document, cx| {
        document.set(at("/paths/~1visits/post/summary"), "Book", cx);
    });
    opened.cx.run_until_parked();
    assert!(opened.panel.read_with(opened.cx, is_dirty));
}

#[gpui_kit::test]
fn copying_as_curl_keeps_words_that_match_the_user_name(cx: &mut TestAppContext) {
    let opened = open(book_visit(), cx);
    let (slots, vault) = opened.document.read_with(opened.cx, |document, _| {
        (document.credential_slots(), document.vault().clone())
    });
    for slot in slots.into_iter().filter(|slot| slot.scheme == "cafeLogin") {
        let value = match slot.field {
            CredentialField::Username => "Mochi",
            _ => "purr-secret",
        };
        vault.update(opened.cx, |vault, cx| vault.set(slot, value, cx));
    }
    opened.panel.update(opened.cx, |panel, cx| panel.copy_as_curl(cx));
    opened.cx.run_until_parked();
    let copied = opened.cx.read_from_clipboard().and_then(|item| item.text()).unwrap();
    assert!(copied.contains("Mochi"), "{copied}");
}
