use gpui_kit::component::input::{EditorState, InputEvent};
use gpui_kit::{Context, Entity, Focusable, Subscription, Window};
use kitten_ui::code_editor::{CodeLanguage, editor_state};

use super::{RequestPanel, RequestTab};
use crate::request::BodyKind;

pub(super) struct BodyEditor {
    pub state: Entity<EditorState>,
    language: CodeLanguage,
    shown: String,
    _typing: Subscription,
}

impl BodyEditor {
    fn new(language: CodeLanguage, text: &str, window: &mut Window, cx: &mut Context<RequestPanel>) -> Self {
        let state = editor_state(language, text.to_owned(), window, cx);
        let typing = cx.subscribe(&state, |panel, state, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let text = state.read(cx).value().to_string();
                panel.on_body_typed(text, cx);
            }
        });
        Self {
            state,
            language,
            shown: text.to_owned(),
            _typing: typing,
        }
    }

    fn follow(&mut self, text: &str, window: &mut Window, cx: &mut Context<RequestPanel>) {
        if self.shown == text {
            return;
        }
        text.clone_into(&mut self.shown);
        self.state.update(cx, |state, cx| {
            let cursor = state.cursor().min(text.len());
            state.replace_all(text.to_owned(), window, cx);
            if state.focus_handle(cx).is_focused(window) {
                state.set_selected_range(cursor..cursor, cx);
            }
        });
    }
}

impl RequestPanel {
    pub(super) fn sync_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab(cx) != RequestTab::Body {
            return;
        }
        let Some(body) = self.draft(cx).map(|draft| &draft.body) else {
            return;
        };
        let Some(content_type) = &body.content_type else { return };
        if BodyKind::of(content_type) != BodyKind::Text {
            return;
        }
        let language = CodeLanguage::for_content_type(content_type);
        let text = body.text.clone();
        match &mut self.editor {
            Some(editor) if editor.language == language => editor.follow(&text, window, cx),
            editor => *editor = Some(BodyEditor::new(language, &text, window, cx)),
        }
    }

    fn on_body_typed(&mut self, text: String, cx: &mut Context<Self>) {
        let is_known = self.draft(cx).is_some_and(|draft| draft.body.text == text);
        if let Some(editor) = &mut self.editor {
            editor.shown.clone_from(&text);
        }
        if !is_known {
            self.edit(|draft| draft.body.text = text, cx);
        }
    }
}
