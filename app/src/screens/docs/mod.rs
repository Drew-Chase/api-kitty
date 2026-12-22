mod blocks;
mod describe;
mod view;

use gpui_kit::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent,
    ListAlignment, ListOffset, ListState, ParentElement, Render, SharedString, Styled, Subscription, Window,
    base::dock::{Panel, PanelEvent},
    component::scroll::ScrollableElement,
    div, list, px,
};
use kitten_ui::{
    dock::{PanelFace, PanelMark},
    empty_state::EmptyState,
    icon::Icon,
    mascot::Mascot,
    pixel::FocusRing,
};

use crate::state::{AppState, DocumentEvent, OpenDocument, OperationKey, View, WorkspaceEvent};
use blocks::Block;

const OVERDRAW: f32 = 400.;
const LINE_STEP: f32 = 40.;
const PAGE_STEP: f32 = 320.;

pub struct DocsPanel {
    state: AppState,
    focus: FocusHandle,
    document: Option<Entity<OpenDocument>>,
    shown: Option<OperationKey>,
    blocks: Vec<Block>,
    list: ListState,
    document_events: Option<Subscription>,
    _workspace_events: Subscription,
}

impl DocsPanel {
    pub fn new(state: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let workspace_events = cx.subscribe(&state.workspace, |panel, _, event, cx| {
            if matches!(event, WorkspaceEvent::ActiveDocumentChanged) {
                panel.follow_document(cx);
            }
        });
        let mut panel = Self {
            state,
            focus: cx.focus_handle(),
            document: None,
            shown: None,
            blocks: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)),
            document_events: None,
            _workspace_events: workspace_events,
        };
        panel.follow_document(cx);
        panel
    }

    fn follow_document(&mut self, cx: &mut Context<Self>) {
        self.document = self.state.active_document(cx);
        self.document_events = self.document.as_ref().map(|document| {
            cx.subscribe(document, |panel, _, event, cx| match event {
                DocumentEvent::ActiveOperationChanged | DocumentEvent::Changed(_) => panel.show_operation(cx),
                _ => {}
            })
        });
        self.shown = None;
        self.show_operation(cx);
    }

    fn show_operation(&mut self, cx: &mut Context<Self>) {
        let document = self.document.as_ref().map(|document| document.read(cx));
        let key = document.and_then(|document| document.active_operation().cloned());
        let blocks = match (document, &key) {
            (Some(document), Some(key)) => blocks::of(document.outline(), document.spec().value(), key),
            _ => Vec::new(),
        };
        if key == self.shown && blocks == self.blocks {
            return;
        }
        let top = (key == self.shown).then(|| self.list.logical_scroll_top());
        self.shown = key;
        self.blocks = blocks;
        self.list.reset(self.blocks.len());
        if let Some(ListOffset {
            item_ix,
            offset_in_item,
        }) = top
        {
            self.list.scroll_to(ListOffset {
                item_ix: item_ix.min(self.blocks.len()),
                offset_in_item,
            });
        }
        cx.notify();
    }

    fn open_schema(&mut self, name: SharedString, cx: &mut Context<Self>) {
        if let Some(document) = self.document.clone() {
            document.update(cx, |document, cx| document.select_schema(Some(name.to_string()), cx));
            let workspace = self.state.workspace.clone();
            workspace.update(cx, |workspace, cx| workspace.show_view(View::Schemas, cx));
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let distance = match event.keystroke.key.as_str() {
            "up" => -LINE_STEP,
            "down" => LINE_STEP,
            "pageup" => -PAGE_STEP,
            "pagedown" => PAGE_STEP,
            "home" => {
                self.list.scroll_to(ListOffset::default());
                0.
            }
            "end" => {
                self.list.scroll_to_end();
                0.
            }
            _ => return,
        };
        cx.stop_propagation();
        self.list.scroll_by(px(distance));
        cx.notify();
    }
}

impl EventEmitter<PanelEvent> for DocsPanel {}

impl Focusable for DocsPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Panel for DocsPanel {
    fn panel_name(&self) -> &'static str {
        "docs"
    }
}

impl PanelFace for DocsPanel {
    fn title(&self, _: &App) -> SharedString {
        "Docs".into()
    }

    fn mark(&self, _: &App) -> Option<PanelMark> {
        Some(PanelMark::Icon(Icon::File))
    }
}

impl Render for DocsPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shows_focus = self.focus.is_focused(window) && window.last_input_was_keyboard();
        let content = div()
            .id("docs")
            .track_focus(&self.focus.clone().tab_index(0).tab_stop(true))
            .on_key_down(cx.listener(Self::on_key))
            .relative()
            .size_full()
            .min_h_0();
        if self.blocks.is_empty() {
            return content.child(
                EmptyState::new(Mascot::Idle, "No docs to show")
                    .message("Choose an endpoint to read what the spec says about it."),
            );
        }
        let render_block = cx.processor(|panel, index: usize, _, cx| panel.render_block(index, cx));
        content
            .child(list(self.list.clone(), render_block).size_full())
            .vertical_scrollbar(&self.list)
            .children(FocusRing::Inside.when(shows_focus, cx))
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/docs/mod.rs"]
mod tests;
