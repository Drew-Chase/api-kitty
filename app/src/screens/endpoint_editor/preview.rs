use std::ops::Range;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, HighlightStyle,
    InteractiveElement, IntoElement, KeyDownEvent, ListHorizontalSizingBehavior, ParentElement, Render, Role,
    ScrollStrategy, SharedString, StatefulInteractiveElement, Styled, StyledText, Subscription, Task,
    UniformListScrollHandle, Window,
    base::dock::{Panel, PanelEvent},
    component::{
        ActiveTheme,
        highlighter::SyntaxHighlighter,
        input::Rope,
        scroll::{ScrollableElement, ScrollbarAxis},
    },
    div,
    prelude::FluentBuilder,
    px, uniform_list,
};
use kitten_spec::Format;
use kitten_ui::{
    dock::{PanelFace, PanelMark},
    pixel::FocusRing,
    prelude::*,
    theme::Theme,
};

use super::excerpt::Excerpt;
use crate::state::{AppState, ChangeOrigin, DocumentEvent, OpenDocument, OperationKey, Snapshot, WorkspaceEvent};

const FORMATS: [Format; 2] = [Format::Yaml, Format::Json];
const PAGE: usize = 20;

struct Preview {
    excerpt: Excerpt,
    highlighter: SyntaxHighlighter,
}

impl Preview {
    fn read(snapshot: &Snapshot, key: &OperationKey, format: Format) -> Option<Self> {
        let excerpt = Excerpt::read(&snapshot.document, key, format)?;
        let mut highlighter = SyntaxHighlighter::new(match format {
            Format::Yaml => "yaml",
            Format::Json => "json",
        });
        highlighter.update(None, &Rope::from(excerpt.text.as_str()), None);
        Some(Self { excerpt, highlighter })
    }
}

pub struct SpecPreviewPanel {
    state: AppState,
    focus: FocusHandle,
    document: Option<Entity<OpenDocument>>,
    key: Option<OperationKey>,
    format: Option<Format>,
    preview: Option<Preview>,
    changed: Range<usize>,
    top: usize,
    scroll: UniformListScrollHandle,
    reading: Option<Task<()>>,
    document_events: Option<Subscription>,
    _workspace_events: Subscription,
}

impl SpecPreviewPanel {
    pub fn new(state: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let workspace_events = cx.subscribe(&state.workspace, |panel, _, event, cx| {
            if matches!(event, WorkspaceEvent::ActiveDocumentChanged) {
                panel.follow_active_document(cx);
            }
        });
        let mut panel = Self {
            state,
            focus: cx.focus_handle(),
            document: None,
            key: None,
            format: None,
            preview: None,
            changed: 0..0,
            top: 0,
            scroll: UniformListScrollHandle::new(),
            reading: None,
            document_events: None,
            _workspace_events: workspace_events,
        };
        panel.follow_active_document(cx);
        panel
    }

    fn follow_active_document(&mut self, cx: &mut Context<Self>) {
        self.document = self.state.active_document(cx);
        self.format = None;
        self.document_events = self
            .document
            .as_ref()
            .map(|document| cx.subscribe(document, Self::on_document_event));
        self.start_over(cx);
    }

    fn on_document_event(&mut self, _: Entity<OpenDocument>, event: &DocumentEvent, cx: &mut Context<Self>) {
        match event {
            DocumentEvent::ActiveOperationChanged => self.start_over(cx),
            DocumentEvent::Changed(origin) => {
                if let ChangeOrigin::Moved { from, to } = origin
                    && self.key.as_ref() == Some(from)
                {
                    self.key = Some(to.clone());
                }
                self.read(true, cx);
            }
            _ => {}
        }
    }

    fn start_over(&mut self, cx: &mut Context<Self>) {
        let document = self.document.as_ref().map(|document| document.read(cx));
        self.key = document.and_then(|document| document.active_operation().cloned());
        self.preview = None;
        self.read(false, cx);
    }

    fn read(&mut self, marks_changes: bool, cx: &mut Context<Self>) {
        cx.notify();
        let (Some(document), Some(key)) = (&self.document, self.key.clone()) else {
            self.reading = None;
            return;
        };
        let snapshot = Arc::clone(document.read(cx).snapshot());
        if snapshot.document.syntax_error().is_some() {
            self.reading = None;
            return;
        }
        let format = self.format.unwrap_or(snapshot.document.format());
        let read = cx.background_spawn(async move { Preview::read(&snapshot, &key, format) });
        self.reading = Some(cx.spawn(async move |panel, cx| {
            let preview = read.await;
            let _ = panel.update(cx, |panel, cx| panel.show(preview, marks_changes, cx));
        }));
    }

    fn show(&mut self, preview: Option<Preview>, marks_changes: bool, cx: &mut Context<Self>) {
        self.changed = match (&preview, &self.preview) {
            (Some(now), Some(before)) if marks_changes => now.excerpt.changed_since(&before.excerpt),
            _ => 0..0,
        };
        self.preview = preview;
        if !self.changed.is_empty() {
            self.top = self.changed.start;
            let last = self.changed.end - 1;
            let target = if self.changed.len() < PAGE { last } else { self.top };
            self.scroll.scroll_to_item(target, ScrollStrategy::Nearest);
        } else if !marks_changes {
            self.top = 0;
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        }
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let count = self.preview.as_ref().map_or(0, |preview| preview.excerpt.lines.len());
        let last = count.saturating_sub(1);
        self.top = match event.keystroke.key.as_str() {
            "up" => self.top.saturating_sub(1),
            "down" => (self.top + 1).min(last),
            "pageup" => self.top.saturating_sub(PAGE),
            "pagedown" => (self.top + PAGE).min(last),
            "home" => 0,
            "end" => last,
            _ => return,
        };
        cx.stop_propagation();
        self.scroll.scroll_to_item(self.top, ScrollStrategy::Top);
        cx.notify();
    }

    fn choose_format(&mut self, format: Format, cx: &mut Context<Self>) {
        self.format = Some(format);
        self.read(false, cx);
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let written = self.document.as_ref().map(|document| document.read(cx).spec().format());
        let written = written.unwrap_or(Format::Yaml);
        let shown = self.format.unwrap_or(written);
        let explained = match shown == written {
            true => "What this form writes to the file".to_owned(),
            false => format!("The same endpoint as {shown}. The file stays {written}."),
        };
        let select = Select::new(
            "preview-format",
            "Format",
            FORMATS.iter().position(|format| *format == shown),
        )
        .options(FORMATS.map(|format| format.to_string()))
        .on_select(cx.listener(|panel, index: &usize, _, cx| panel.choose_format(FORMATS[*index], cx)));
        let text = note(explained).truncate().color(cx.colors().muted);
        line()
            .flex_none()
            .px(px(10.))
            .py(px(8.))
            .line_below(cx)
            .child(div().flex_1().min_w_0().child(text))
            .child(select)
    }

    fn message(&self, cx: &App) -> Option<AnyElement> {
        let document = self.document.as_ref().map(|document| document.read(cx));
        let problem = document.and_then(|document| document.spec().syntax_error());
        let message = match (document, problem, &self.key) {
            (None, ..) => "Open an OpenAPI file to see what the form writes.".to_owned(),
            (_, Some(problem), _) => format!("The preview comes back when line {} is fixed.", problem.line),
            (_, _, None) => "Choose an endpoint to see its part of the file.".to_owned(),
            _ if self.preview.is_some() || self.reading_is_first() => return None,
            _ => "This endpoint is no longer in the spec.".to_owned(),
        };
        Some(EmptyState::plain().message(message).into_any_element())
    }

    fn reading_is_first(&self) -> bool {
        self.preview.is_none() && self.reading.as_ref().is_some_and(|reading| !reading.is_ready())
    }

    fn rows(&self, visible: Range<usize>, cx: &App) -> Vec<AnyElement> {
        let Some(preview) = &self.preview else {
            return Vec::new();
        };
        let lines = &preview.excerpt.lines;
        let (Some(first), Some(last)) = (lines.get(visible.start), lines.get(visible.end.saturating_sub(1))) else {
            return Vec::new();
        };
        let range = first.range.start..last.range.end;
        let styles = preview.highlighter.styles(&range, &*cx.theme().highlight_theme);
        visible
            .map(|index| self.row(index, &preview.excerpt, &styles, cx).into_any_element())
            .collect()
    }

    fn row(
        &self,
        index: usize,
        excerpt: &Excerpt,
        styles: &[(Range<usize>, HighlightStyle)],
        cx: &App,
    ) -> impl IntoElement + use<> {
        let colors = cx.colors();
        let size = Theme::global(cx).code_size;
        let height = px((size * 20. / 13.).round());
        let line = &excerpt.lines[index];
        let number = note(line.number.to_string()).color(colors.muted);
        let text = SharedString::from(excerpt.line(index).to_owned());
        div()
            .id(index)
            .flex()
            .min_w_full()
            .h(height)
            .line_height(height)
            .pr(px(16.))
            .whitespace_nowrap()
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(px(size))
            .text_color(colors.text)
            .when(self.changed.contains(&index), |row| row.bg(colors.selected))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_end()
                    .w(px(46.))
                    .pr(px(14.))
                    .child(number),
            )
            .child(StyledText::new(text).with_highlights(styles_within(styles, &line.range)))
    }
}

fn styles_within(
    styles: &[(Range<usize>, HighlightStyle)],
    line: &Range<usize>,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let overlapping = styles.iter().filter_map(|(range, style)| {
        let (start, end) = (range.start.max(line.start), range.end.min(line.end));
        (start < end).then(|| (start - line.start..end - line.start, *style))
    });
    overlapping.collect()
}

impl EventEmitter<PanelEvent> for SpecPreviewPanel {}

impl Focusable for SpecPreviewPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for SpecPreviewPanel {
    fn panel_name(&self) -> &'static str {
        "spec-preview"
    }
}

impl PanelFace for SpecPreviewPanel {
    fn title(&self, _: &App) -> SharedString {
        "Spec preview".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::Code))
    }
}

impl Render for SpecPreviewPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div().size_full().min_h_0().flex().flex_col().bg(cx.colors().sunken);
        let header = div().flex_none().bg(cx.colors().panel).child(self.header(cx));
        if let Some(message) = self.message(cx) {
            return root.track_focus(&self.focus).child(header).child(message);
        }
        let Some(excerpt) = self.preview.as_ref().map(|preview| &preview.excerpt) else {
            return root.track_focus(&self.focus).child(header);
        };
        let shows_focus = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let list = uniform_list(
            "lines",
            excerpt.lines.len(),
            cx.processor(|panel, visible: Range<usize>, _, cx| panel.rows(visible, cx)),
        )
        .size_full()
        .pt(px(8.))
        .pb(px(18.))
        .with_width_from_item(excerpt.widest())
        .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
        .track_scroll(&self.scroll);
        let text = div()
            .id("spec-text")
            .role(Role::Document)
            .aria_label("Spec preview")
            .relative()
            .flex_1()
            .min_h_0()
            .track_focus(&self.focus.clone().tab_index(0).tab_stop(true))
            .on_key_down(cx.listener(Self::on_key))
            .child(list)
            .scrollbar(&self.scroll, ScrollbarAxis::Both)
            .children(FocusRing::Inside.when(shows_focus, cx));
        root.child(header).child(text)
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/endpoint_editor/preview.rs"]
mod tests;
