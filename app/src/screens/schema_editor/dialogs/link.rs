use std::ops::Range;
use std::sync::Arc;

use gpui_kit::{
    Context, Entity, EventEmitter, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render,
    ScrollStrategy, SharedString, Styled, Subscription, UniformListScrollHandle, Window,
    component::input::{InputEvent, InputState},
    div, px, uniform_list,
};
use kitten_ui::prelude::*;
use kitten_ui::text_field::text_state;

use crate::screens::schema_editor::model::clip;
use crate::state::Snapshot;

const HEIGHT: f32 = 306.;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkEvent {
    Closed,
    Chosen(String),
}

pub struct LinkDialog {
    snapshot: Arc<Snapshot>,
    filter: Entity<InputState>,
    shown: Vec<usize>,
    highlighted: usize,
    scroll: UniformListScrollHandle,
    _filter_events: Subscription,
}

impl EventEmitter<LinkEvent> for LinkDialog {}

impl LinkDialog {
    pub fn new(snapshot: Arc<Snapshot>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = text_state("", "Filter schemas", window, cx);
        let filter_events = cx.subscribe_in(&filter, window, |dialog, _, event: &InputEvent, _, cx| match event {
            InputEvent::Change => dialog.apply_filter(cx),
            InputEvent::PressEnter { .. } => dialog.choose(dialog.highlighted, cx),
            _ => {}
        });
        cx.on_next_frame(window, |dialog, window, cx| {
            dialog.filter.update(cx, |filter, cx| filter.focus(window, cx));
        });
        Self {
            shown: matching_schemas(&snapshot, ""),
            snapshot,
            filter,
            highlighted: 0,
            scroll: UniformListScrollHandle::new(),
            _filter_events: filter_events,
        }
    }

    fn apply_filter(&mut self, cx: &mut Context<Self>) {
        self.shown = matching_schemas(&self.snapshot, &self.filter.read(cx).value());
        self.highlighted = 0;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    fn name(&self, row: usize) -> Option<&str> {
        let schema = self.snapshot.outline.schemas.get(*self.shown.get(row)?)?;
        Some(&schema.name)
    }

    fn choose(&self, row: usize, cx: &mut Context<Self>) {
        if let Some(name) = self.name(row) {
            cx.emit(LinkEvent::Chosen(name.to_owned()));
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let last = self.shown.len().saturating_sub(1);
        self.highlighted = match event.keystroke.key.as_str() {
            "up" => self.highlighted.saturating_sub(1),
            "down" => (self.highlighted + 1).min(last),
            _ => return,
        };
        cx.stop_propagation();
        self.scroll.scroll_to_item(self.highlighted, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn row(&self, row: usize, cx: &Context<Self>) -> impl IntoElement + use<> {
        let name = clip(self.name(row).unwrap_or_default());
        Row::new(("link", row))
            .accessible_label(SharedString::from(name.clone()))
            .highlighted(row == self.highlighted)
            .tab_stop(false)
            .child(icon(Icon::Braces))
            .child(code(name).truncate())
            .on_click(cx.listener(move |dialog, _, _, cx| dialog.choose(row, cx)))
    }
}

pub fn matching_schemas(snapshot: &Snapshot, filter: &str) -> Vec<usize> {
    let wanted = filter.trim().to_lowercase();
    let schemas = snapshot.outline.schemas.iter().enumerate();
    let matching = schemas.filter(|(_, schema)| wanted.is_empty() || schema.name.to_lowercase().contains(&wanted));
    let mut matching: Vec<_> = matching
        .map(|(index, schema)| (schema.name.to_lowercase(), index))
        .collect();
    matching.sort_unstable();
    matching.into_iter().map(|(_, index)| index).collect()
}

impl Render for LinkDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = uniform_list(
            "links",
            self.shown.len(),
            cx.processor(|dialog, rows: Range<usize>, _, cx| rows.map(|row| dialog.row(row, cx)).collect::<Vec<_>>()),
        )
        .size_full()
        .track_scroll(&self.scroll);
        let empty = self.shown.is_empty().then(|| {
            div()
                .absolute()
                .top(px(8.))
                .left(px(14.))
                .child(note("No schema has that name").color(cx.colors().muted))
        });
        Dialog::new("schema-link-dialog", "Link to a schema")
            .width(440.)
            .on_close(cx.listener(|_, (), _, cx| cx.emit(LinkEvent::Closed)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .capture_key_down(cx.listener(Self::on_key))
                    .child(
                        div().p(px(12.)).child(
                            TextField::new(&self.filter)
                                .accessible_label("Filter schemas")
                                .icon(Icon::Search),
                        ),
                    )
                    .child(div().relative().h(px(HEIGHT)).child(list).children(empty)),
            )
    }
}
