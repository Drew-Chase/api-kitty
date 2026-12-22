use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui_kit::{
    App, AppContext, Entity, Hsla, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window,
    component::input::{
        Editor, EditorState, LineDecoration, LineDecorationCollection, LineDecorationProvider, TabSize,
    },
    div, px,
};

use crate::{
    fonts,
    theme::{Theme, ThemeContext},
};

const INDENT: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeLanguage {
    Json,
    Yaml,
    Plain,
}

impl CodeLanguage {
    pub fn for_content_type(content_type: &str) -> Self {
        let essence = content_type
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if essence.ends_with("json") {
            Self::Json
        } else if essence.ends_with("yaml") || essence.ends_with("yml") {
            Self::Yaml
        } else {
            Self::Plain
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Yaml => "yaml",
            Self::Plain => "text",
        }
    }
}

pub fn editor_state(
    language: CodeLanguage,
    text: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<EditorState> {
    cx.new(|cx| {
        EditorState::new(window, cx)
            .language(language.name())
            .line_number(true)
            .folding(false)
            .indent_guides(false)
            .soft_wrap(false)
            .tab_size(TabSize {
                tab_size: INDENT,
                hard_tabs: false,
            })
            .active_line_only_when_focused(true)
            .default_value(text)
    })
}

#[derive(IntoElement)]
pub struct CodeEditor {
    state: Entity<EditorState>,
    label: SharedString,
    read_only: bool,
}

impl CodeEditor {
    pub fn new(state: &Entity<EditorState>) -> Self {
        Self {
            state: state.clone(),
            label: "Source".into(),
            read_only: false,
        }
    }

    pub fn accessible_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }
}

impl RenderOnce for CodeEditor {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = Theme::global(cx).code_size;
        div().size_full().min_h_0().bg(cx.colors().sunken).child(
            Editor::new(&self.state)
                .appearance(false)
                .bordered(false)
                .readonly(self.read_only)
                .aria_label(self.label)
                .h(gpui_kit::relative(1.))
                .font_family(fonts::MONO)
                .text_size(px(size))
                .line_height(px(line_height(size))),
        )
    }
}

pub(crate) fn line_height(code_size: f32) -> f32 {
    (code_size * 20. / 13.).round()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Problem,
    Current,
}

impl Mark {
    fn background(self, cx: &App) -> Hsla {
        match self {
            Self::Problem => cx.colors().server.opacity(0.18),
            Self::Current => cx.colors().selected,
        }
    }
}

#[derive(Default)]
struct MarkedLines {
    lines: RefCell<Vec<(usize, Mark)>>,
}

impl LineDecorationProvider for MarkedLines {
    fn line_decorations(&self, rows: Range<usize>, cx: &App) -> Vec<LineDecoration> {
        self.lines
            .borrow()
            .iter()
            .filter(|(line, _)| rows.contains(&(line - 1)))
            .map(|(line, mark)| LineDecoration::new(line - 1).with_background(mark.background(cx)))
            .collect()
    }
}

pub struct LineMarks {
    marked: Rc<MarkedLines>,
    collection: LineDecorationCollection,
}

impl LineMarks {
    pub fn new(state: &Entity<EditorState>, cx: &mut App) -> Self {
        let marked = Rc::new(MarkedLines::default());
        let provider = marked.clone();
        let collection = state.update(cx, |state, cx| state.create_line_decorations_collection(provider, cx));
        Self { marked, collection }
    }

    pub fn set(&self, problem_lines: &[usize], current_line: Option<usize>, cx: &mut App) {
        *self.marked.lines.borrow_mut() = marks(problem_lines, current_line);
        self.collection.set_provider(self.marked.clone(), cx);
    }
}

fn marks(problem_lines: &[usize], current_line: Option<usize>) -> Vec<(usize, Mark)> {
    let problems = problem_lines.iter().map(|line| (*line, Mark::Problem));
    let current = current_line.filter(|line| !problem_lines.contains(line));
    let current = current.map(|line| (line, Mark::Current));
    problems.chain(current).filter(|(line, _)| *line > 0).collect()
}

#[cfg(test)]
#[path = "../tests/code_editor.rs"]
mod tests;
