use gpui_kit::{
    Context, Entity, EntityId, Focusable, InteractiveElement, IntoElement, ParentElement, Render, Role,
    StatefulInteractiveElement, Styled, Subscription, Window,
    component::input::{EditorState, InputEvent, Redo, Undo},
    div, point, px,
};
use kitten_spec::{Format, Pointer, Severity};
use kitten_ui::{
    code_editor::{LineMarks, editor_state},
    prelude::*,
    theme::Theme,
};

use super::memory::{MemoryEvent, SourceMemory};
use super::subject::{Subject, subject_of};
use super::text::{Hunk, LineEndings, format_json, line_start};
use crate::state::{ChangeOrigin, DocumentEvent, OpenDocument};

const LINES_ABOVE_JUMP: usize = 6;
const DEEPEST_CRUMBS: usize = 4;

pub struct Buffer {
    document: Entity<OpenDocument>,
    memory: Entity<SourceMemory>,
    editor: Entity<EditorState>,
    marks: LineMarks,
    endings: LineEndings,
    cursor_line: usize,
    subject: Subject,
    is_behind: bool,
    _subscriptions: Vec<Subscription>,
}

impl Buffer {
    pub fn new(
        document: Entity<OpenDocument>,
        memory: Entity<SourceMemory>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let spec = document.read(cx).spec();
        let language = match spec.format() {
            Format::Yaml => CodeLanguage::Yaml,
            Format::Json => CodeLanguage::Json,
        };
        let endings = LineEndings::of(spec.text());
        let text = endings.to_editor(spec.text());
        let editor = editor_state(language, text, window, cx);
        let is_behind = document.read(cx).has_pending_source();
        if is_behind {
            document.update(cx, |document, cx| document.settle(cx)).detach();
        }
        let marks = LineMarks::new(&editor, cx);
        let subscriptions = vec![
            cx.subscribe(&editor, |buffer, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    buffer.send_typing(cx);
                }
            }),
            cx.observe(&editor, |buffer, _, cx| buffer.follow_cursor(cx)),
            cx.subscribe_in(&document, window, Self::on_document_event),
            cx.subscribe_in(&memory, window, |buffer, _, event, window, cx| {
                if *event == MemoryEvent::JumpRequested(buffer.document.entity_id()) {
                    buffer.take_jump(window, cx);
                }
            }),
        ];
        let mut buffer = Self {
            document,
            memory,
            editor,
            marks,
            endings,
            cursor_line: 0,
            subject: subject_of(&serde_json::Value::Null, &Pointer::root()),
            is_behind,
            _subscriptions: subscriptions,
        };
        buffer.take_jump(window, cx);
        buffer.follow_cursor(cx);
        buffer.mark_lines(cx);
        buffer
    }

    pub fn editor(&self) -> &Entity<EditorState> {
        &self.editor
    }

    fn id(&self) -> EntityId {
        self.document.entity_id()
    }

    fn send_typing(&mut self, cx: &mut Context<Self>) {
        let typed = self.endings.to_file(&self.editor.read(cx).value());
        let document = self.document.read(cx);
        if document.has_pending_source() || typed != document.spec().text() {
            self.document.update(cx, |document, cx| document.type_source(typed, cx));
        }
    }

    fn follow_cursor(&mut self, cx: &mut Context<Self>) {
        let line = self.editor.read(cx).cursor_position().line as usize + 1;
        if line == self.cursor_line {
            return;
        }
        self.cursor_line = line;
        self.find_subject(cx);
        let id = self.id();
        self.memory.update(cx, |memory, cx| memory.set_cursor(id, line, cx));
        self.mark_lines(cx);
        cx.notify();
    }

    fn find_subject(&mut self, cx: &mut Context<Self>) {
        let spec = self.document.read(cx).spec();
        let cursor = spec.pointer_at_line(self.cursor_line).unwrap_or_default();
        self.subject = subject_of(spec.value(), &cursor);
    }

    fn mark_lines(&mut self, cx: &mut Context<Self>) {
        let problems = self.document.read(cx).problems();
        let errors = problems.iter().filter(|problem| problem.severity == Severity::Error);
        let lines: Vec<usize> = errors.map(|problem| problem.line).collect();
        self.marks.set(&lines, Some(self.cursor_line), cx);
    }

    fn on_document_event(
        &mut self,
        _: &Entity<OpenDocument>,
        event: &DocumentEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            DocumentEvent::Changed(origin) => {
                let is_own_typing = *origin == ChangeOrigin::Source && !std::mem::take(&mut self.is_behind);
                if !is_own_typing && !self.document.read(cx).has_pending_source() {
                    self.show_document_text(*origin == ChangeOrigin::History, window, cx);
                }
                self.find_subject(cx);
                cx.notify();
            }
            DocumentEvent::ProblemsChanged => {
                self.mark_lines(cx);
                cx.notify();
            }
            _ => {}
        }
    }

    fn show_document_text(&mut self, goes_to_change: bool, window: &mut Window, cx: &mut Context<Self>) {
        let file = self.document.read(cx).spec().text();
        self.endings = LineEndings::of(file);
        let new = self.endings.to_editor(file);
        let editor = self.editor.read(cx);
        let old = editor.value();
        if old.as_ref() == new {
            return;
        }
        let hunk = Hunk::between(&old, &new);
        let visible = editor.visible_row_range();
        let mut scroll = editor.scroll_offset();
        let cursor = if goes_to_change {
            hunk.new_end
        } else {
            hunk.carry(&old, &new, editor.cursor())
        };
        let first_visible = visible.as_ref().map_or(0, |rows| rows.start);
        let added = hunk.lines_added_above(&old, &new, first_visible);
        scroll.y -= px(added as f32 * line_height(cx));
        let changed_line = super::text::line_at(&new, cursor);
        let is_off_screen = goes_to_change && visible.is_some_and(|rows| !rows.contains(&changed_line));
        if is_off_screen {
            scroll = point(px(0.), scroll_to_line(changed_line, cx));
        }
        self.editor.update(cx, |editor, cx| {
            editor.set_value(new, window, cx);
            editor.set_selected_range(cursor..cursor, cx);
            editor.set_scroll_offset(scroll, cx);
        });
        self.cursor_line = 0;
        self.follow_cursor(cx);
    }

    fn take_jump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.id();
        let Some(line) = self.memory.update(cx, |memory, _| memory.take_jump(id)) else {
            return;
        };
        self.go_to_line(line, window, cx);
    }

    pub fn go_to_line(&mut self, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        let index = line.saturating_sub(1);
        let scroll = point(px(0.), scroll_to_line(index, cx));
        self.editor.update(cx, |editor, cx| {
            let text = editor.value();
            let start = line_start(&text, index);
            let indent = text[start..].len() - text[start..].trim_start_matches(' ').len();
            editor.set_selected_range(start + indent..start + indent, cx);
            editor.set_scroll_offset(scroll, cx);
            editor.focus(window, cx);
        });
        self.follow_cursor(cx);
    }

    fn undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        if self.editor.focus_handle(cx).is_focused(window) {
            cx.stop_propagation();
            self.document.update(cx, |document, cx| document.undo(cx));
        }
    }

    fn redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        if self.editor.focus_handle(cx).is_focused(window) {
            cx.stop_propagation();
            self.document.update(cx, |document, cx| document.redo(cx));
        }
    }

    fn format(&mut self, cx: &mut Context<Self>) {
        self.document.update(cx, |document, cx| {
            document.edit(
                |spec| {
                    let formatted = format_json(spec.text());
                    spec.set_text(formatted);
                    Ok(())
                },
                cx,
            );
        });
    }

    fn crumbs(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (muted, hover) = (cx.colors().muted, cx.colors().hover);
        let segments = self.subject.pointer.segments();
        let skipped = segments.len().saturating_sub(DEEPEST_CRUMBS);
        let crumbs = segments.iter().enumerate().skip(skipped).map(|(index, segment)| {
            let target = segments[..=index]
                .iter()
                .fold(Pointer::root(), |pointer, part| pointer.child(part));
            let text = segment.clone();
            line()
                .flex_none()
                .gap(px(8.))
                .children((index > 0).then(|| code("›").color(muted)))
                .child(
                    div()
                        .id(("crumb", index))
                        .role(Role::Button)
                        .aria_label(format!("Go to {text}"))
                        .tab_index(0)
                        .cursor_pointer()
                        .focus_visible(|crumb| crumb.bg(hover))
                        .on_click(cx.listener(move |buffer, _, _, cx| {
                            let target = target.clone();
                            buffer.document.update(cx, |document, cx| document.reveal(target, cx));
                        }))
                        .child(code(text).color(muted)),
                )
        });
        line()
            .flex_1()
            .overflow_hidden()
            .children((skipped > 0).then(|| code("…").color(muted)))
            .children(crumbs)
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let spec = self.document.read(cx).spec();
        let is_json = spec.format() == Format::Json;
        let is_broken = spec.syntax_error().is_some();
        let format = Button::new("format", "Format")
            .icon(Icon::Code)
            .disabled(!is_json || is_broken)
            .tooltip(if is_json {
                "Lay out the JSON again"
            } else {
                "YAML keeps your own layout and comments"
            })
            .on_click(cx.listener(|buffer, _, _, cx| buffer.format(cx)));
        toolbar()
            .line_below(cx)
            .gap(px(12.))
            .child(Chip::new(if is_json { "JSON" } else { "YAML" }))
            .child(self.crumbs(cx))
            .child(format)
    }

    fn syntax_notice(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let problem = self.document.read(cx).spec().syntax_error()?;
        let line = problem.line;
        let go = Button::new("go-to-error", "Go to line").on_click(cx.listener(move |buffer, _, window, cx| {
            buffer.go_to_line(line, window, cx);
        }));
        let message = format!("Syntax error on line {line}: {}", problem.message);
        Some(div().p(px(8.)).child(Notice::new(Icon::Warn, message).trailing(go)))
    }
}

fn line_height(cx: &gpui_kit::App) -> f32 {
    (Theme::global(cx).code_size * 20. / 13.).round()
}

fn scroll_to_line(index: usize, cx: &gpui_kit::App) -> gpui_kit::Pixels {
    px(-(index.saturating_sub(LINES_ABOVE_JUMP) as f32) * line_height(cx))
}

impl Render for Buffer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .capture_action(cx.listener(Self::undo))
            .capture_action(cx.listener(Self::redo))
            .child(self.toolbar(cx))
            .children(self.syntax_notice(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(CodeEditor::new(&self.editor).accessible_label("Spec source")),
            )
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/source_view/buffer.rs"]
mod tests;
