use std::ops::Range;
use std::sync::Arc;

use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, ScrollStrategy, SharedString, StatefulInteractiveElement, Styled, Subscription,
    UniformListScrollHandle, Window,
    base::dock::{Panel, PanelEvent},
    component::{
        input::{InputEvent, InputState},
        scroll::{ScrollableElement, ScrollbarAxis},
    },
    div, px, uniform_list,
};
use kitten_spec::Problem;
use kitten_ui::{
    dock::{PanelFace, PanelMark},
    prelude::*,
    text_field::text_state,
};

use super::model::{Counts, Show, is_addition, matching};
use super::row::problem_row;
use crate::screens::source_view::show_line;
use crate::state::{AppState, DocumentEvent, OpenDocument, View, WorkspaceEvent};

const FIX_WIDTH: f32 = 150.;
const EMPTY_MASCOT_SCALE: u8 = 4;

pub struct ProblemsPanel {
    state: AppState,
    focus: FocusHandle,
    document: Option<Entity<OpenDocument>>,
    problems: Arc<[Problem]>,
    shown: Vec<usize>,
    show: Show,
    filter: Entity<InputState>,
    selected: usize,
    scroll: UniformListScrollHandle,
    document_events: Option<Subscription>,
    _subscriptions: Vec<Subscription>,
}

impl ProblemsPanel {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        crate::screens::source_view::remember_places(&state, cx);
        let filter = text_state("", "Filter problems", window, cx);
        let subscriptions = vec![
            cx.subscribe(&state.workspace, |panel, _, event, cx| {
                if matches!(event, WorkspaceEvent::ActiveDocumentChanged) {
                    panel.follow_active_document(cx);
                }
            }),
            cx.subscribe(&filter, |panel, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    panel.list_again(cx);
                }
            }),
        ];
        let mut panel = Self {
            state,
            focus: cx.focus_handle(),
            document: None,
            problems: Arc::from([]),
            shown: Vec::new(),
            show: Show::default(),
            filter,
            selected: 0,
            scroll: UniformListScrollHandle::new(),
            document_events: None,
            _subscriptions: subscriptions,
        };
        panel.follow_active_document(cx);
        panel
    }

    fn follow_active_document(&mut self, cx: &mut Context<Self>) {
        self.document = self.state.active_document(cx);
        self.document_events = self.document.as_ref().map(|document| {
            cx.subscribe(document, |panel, _, event, cx| match event {
                DocumentEvent::ProblemsChanged => panel.list_again(cx),
                DocumentEvent::Changed(_) => cx.notify(),
                _ => {}
            })
        });
        self.selected = 0;
        self.list_again(cx);
    }

    fn list_again(&mut self, cx: &mut Context<Self>) {
        self.problems = match &self.document {
            Some(document) => Arc::clone(document.read(cx).problems()),
            None => Arc::from([]),
        };
        self.shown = matching(&self.problems, self.show, &self.filter.read(cx).value());
        self.selected = self.selected.min(self.shown.len().saturating_sub(1));
        cx.notify();
    }

    fn is_checking(&self, cx: &App) -> bool {
        let document = self.document.as_ref();
        document.is_some_and(|document| document.read(cx).is_checking_problems())
    }

    fn choose(&mut self, index: &usize, cx: &mut Context<Self>) {
        self.show = Show::ALL.get(*index).copied().unwrap_or_default();
        self.selected = 0;
        self.list_again(cx);
    }

    fn open(&mut self, row: usize, cx: &mut Context<Self>) {
        let problem = self.shown.get(row).and_then(|index| self.problems.get(*index));
        let (Some(line), Some(document)) = (problem.map(|problem| problem.line), self.document.clone()) else {
            return;
        };
        self.selected = row;
        self.state
            .workspace
            .update(cx, |workspace, cx| workspace.show_view(View::Source, cx));
        show_line(&self.state, &document, line, cx);
        cx.notify();
    }

    fn fix(&mut self, index: usize, cx: &mut Context<Self>) {
        let fix = self.problems.get(index).and_then(|problem| problem.fix.clone());
        if let (Some(fix), Some(document)) = (fix, &self.document) {
            document.update(cx, |document, cx| document.apply_fix(fix, cx));
        }
    }

    fn move_selection(&mut self, to: usize, cx: &mut Context<Self>) {
        self.selected = to.min(self.shown.len().saturating_sub(1));
        self.scroll.scroll_to_item(self.selected, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            return;
        }
        match event.keystroke.key.as_str() {
            "up" => self.move_selection(self.selected.saturating_sub(1), cx),
            "down" => self.move_selection(self.selected + 1, cx),
            "home" => self.move_selection(0, cx),
            "end" => self.move_selection(usize::MAX, cx),
            "enter" => self.open(self.selected, cx),
            "space" => {
                if let Some(index) = self.shown.get(self.selected) {
                    self.fix(*index, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn rows(
        &mut self,
        visible: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<gpui_kit::AnyElement> {
        let has_keyboard_focus = self.focus.is_focused(window);
        let is_checking = self.is_checking(cx);
        let is_syntax_error = self.is_syntax_error(cx);
        visible
            .filter_map(|row| {
                let index = *self.shown.get(row)?;
                let problem = self.problems.get(index)?;
                let fix = problem.fix.as_ref().map(|fix| {
                    let mark = if is_addition(fix) { Icon::Plus } else { Icon::Pencil };
                    Button::new(("fix", index), fix.label.clone())
                        .icon(mark)
                        .disabled(is_checking)
                        .on_click(cx.listener(move |panel, _, _, cx| {
                            cx.stop_propagation();
                            panel.fix(index, cx);
                        }))
                });
                let is_selected = has_keyboard_focus && row == self.selected;
                let message = if is_syntax_error {
                    format!("Syntax error: {}", problem.message)
                } else {
                    problem.message.clone()
                };
                let element = problem_row(index, problem, message, is_selected, cx)
                    .on_click(cx.listener(move |panel, _, _, cx| panel.open(row, cx)))
                    .child(div().flex().flex_none().justify_end().w(px(FIX_WIDTH)).children(fix));
                Some(element.into_any_element())
            })
            .collect()
    }

    fn summary(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let counts = Counts::of(&self.problems);
        let selected = Show::ALL.iter().position(|show| *show == self.show);
        let filters = Show::ALL.iter().fold(
            SegmentedControl::new("problem-kinds", "Show problems", selected),
            |control, show| control.choice(show.label(counts)),
        );
        let status = self.status_note(cx).map(|text| note(text).color(cx.colors().muted));
        toolbar()
            .line_below(cx)
            .gap(px(12.))
            .child(filters.on_select(cx.listener(|panel, index, _, cx| panel.choose(index, cx))))
            .children(status)
            .child(spacer())
            .child(
                div().w(px(240.)).child(
                    TextField::new(&self.filter)
                        .icon(Icon::Search)
                        .accessible_label("Filter problems"),
                ),
            )
    }

    fn is_syntax_error(&self, cx: &App) -> bool {
        let document = self.document.as_ref();
        document.is_some_and(|document| document.read(cx).spec().syntax_error().is_some())
    }

    fn status_note(&self, cx: &App) -> Option<&'static str> {
        if self.is_checking(cx) {
            return Some("Checking…");
        }
        let message = "Fix the syntax error first. Then the rest is checked.";
        self.is_syntax_error(cx).then_some(message)
    }

    fn list(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        if self.document.is_none() {
            return EmptyState::new(Mascot::Idle, "No spec open")
                .message("Open a spec to check it for problems.")
                .into_any_element();
        }
        if self.problems.is_empty() {
            return self.nothing_found(cx).into_any_element();
        }
        if self.shown.is_empty() {
            return EmptyState::plain()
                .message("No problems match the filter.")
                .into_any_element();
        }
        let rows = uniform_list("problem-rows", self.shown.len(), cx.processor(Self::rows))
            .size_full()
            .track_scroll(&self.scroll);
        div()
            .id("problem-list")
            .role(gpui_kit::Role::List)
            .relative()
            .size_full()
            .track_focus(&self.focus.clone().tab_index(0).tab_stop(true))
            .on_key_down(cx.listener(Self::on_key))
            .child(rows)
            .scrollbar(&self.scroll, ScrollbarAxis::Vertical)
            .into_any_element()
    }

    fn nothing_found(&self, cx: &App) -> impl IntoElement + use<> {
        let (state, title, message) = if self.is_checking(cx) {
            (Mascot::Sending, "Checking…", "Looking through the spec.")
        } else {
            (Mascot::Success, "No problems", "This spec looks good.")
        };
        div()
            .flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap(px(16.))
            .child(mascot(state).scale(EMPTY_MASCOT_SCALE))
            .child(
                column()
                    .gap(px(2.))
                    .child(subheading(title))
                    .child(code(message).color(cx.colors().muted)),
            )
    }
}

impl EventEmitter<PanelEvent> for ProblemsPanel {}

impl Focusable for ProblemsPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for ProblemsPanel {
    fn panel_name(&self) -> &'static str {
        "problems"
    }
}

impl PanelFace for ProblemsPanel {
    fn title(&self, _: &App) -> SharedString {
        "Problems".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Warn))
    }
}

impl Render for ProblemsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let summary = (!self.problems.is_empty()).then(|| self.summary(cx));
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .children(summary)
            .child(div().flex_1().min_h_0().child(self.list(cx)))
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/problems/panel.rs"]
mod tests;
