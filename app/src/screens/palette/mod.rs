mod fuzzy;
mod items;
mod search;
mod uses;

use gpui_kit::component::input::{Enter, Escape, InputEvent, InputState, MoveDown, MoveUp};
use gpui_kit::{
    App, Context, Entity, EventEmitter, Focusable, InteractiveElement, IntoElement, ParentElement, Render,
    ScrollHandle, StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};
use kitten_ui::layout::{column, line};
use kitten_ui::prelude::*;
use kitten_ui::text_field::text_state;

use crate::commands::{self, Command};
use crate::state::{AppState, OperationKey, View};
use items::{Item, Target};
use search::{Section, child_index, search};

const WIDTH: f32 = 640.;
const RESULTS_HEIGHT: f32 = 300.;
const SEARCH_PLACEHOLDER: &str = "Search endpoints, schemas and commands";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaletteEvent {
    Closed,
}

pub struct Palette {
    state: AppState,
    input: Entity<InputState>,
    commands: Vec<Command>,
    items: Vec<Item>,
    sections: Vec<Section>,
    selected: usize,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<PaletteEvent> for Palette {}

impl Palette {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = text_state("", SEARCH_PLACEHOLDER, window, cx);
        let focus = input.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        let subscription = cx.subscribe_in(&input, window, |palette: &mut Palette, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                palette.refresh(cx);
            }
        });
        let commands = commands::all();
        let items = build_items(&state, &commands, cx);
        let mut palette = Self {
            state,
            input,
            commands,
            items,
            sections: Vec::new(),
            selected: 0,
            scroll: ScrollHandle::new(),
            _subscriptions: vec![subscription],
        };
        palette.refresh(cx);
        palette
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let query = self.input.read(cx).value().to_string();
        self.sections = search(&query, &self.items);
        self.selected = 0;
        self.scroll.scroll_to_item(0);
        cx.notify();
    }

    fn shown(&self) -> Vec<usize> {
        self.sections
            .iter()
            .flat_map(|section| section.hits.iter().copied())
            .collect()
    }

    fn move_selection(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.shown().len();
        if count > 0 {
            self.selected = self.selected.saturating_add_signed(step).min(count - 1);
            self.scroll.scroll_to_item(child_index(&self.sections, self.selected));
        }
        cx.notify();
    }

    fn choose(&mut self, position: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(&index) = self.shown().get(position) else {
            return;
        };
        let target = self.items[index].target.clone();
        match target {
            Target::Endpoint(key) => {
                self.open_endpoint(key, cx);
                cx.emit(PaletteEvent::Closed);
            }
            Target::Schema(name) => {
                self.show_schema(name, cx);
                cx.emit(PaletteEvent::Closed);
            }
            Target::Command(command) => self.run_command(command, window, cx),
        }
    }

    fn open_endpoint(&self, key: OperationKey, cx: &mut Context<Self>) {
        if let Some(document) = self.state.active_document(cx) {
            document.update(cx, |document, cx| document.open_operation(key, cx));
        }
        self.state
            .workspace
            .update(cx, |workspace, cx| workspace.show_view(View::Send, cx));
    }

    fn show_schema(&self, name: String, cx: &mut Context<Self>) {
        if let Some(document) = self.state.active_document(cx) {
            document.update(cx, |document, cx| document.select_schema(Some(name), cx));
        }
        self.state
            .workspace
            .update(cx, |workspace, cx| workspace.show_view(View::Schemas, cx));
    }

    fn run_command(&self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(command) = self.commands.get(index) else {
            return;
        };
        let action = command.action.boxed_clone();
        cx.emit(PaletteEvent::Closed);
        window.defer(cx, move |window, cx| window.dispatch_action(action, cx));
    }
}

impl Render for Palette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.colors();
        let dialog = Dialog::new("palette", "Search")
            .without_header()
            .width(WIDTH)
            .child(
                div().p(px(12.)).child(
                    TextField::new(&self.input)
                        .accessible_label("Search")
                        .icon(Icon::Search),
                ),
            )
            .child(self.results(cx))
            .footer(
                line()
                    .gap(px(16.))
                    .child(note("Up and down move").color(colors.muted))
                    .child(note("Enter open").color(colors.muted))
                    .child(note("Esc close").color(colors.muted)),
            );
        div()
            .size_full()
            .capture_action(cx.listener(|palette, _: &MoveUp, _, cx| {
                palette.move_selection(-1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|palette, _: &MoveDown, _, cx| {
                palette.move_selection(1, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|palette, _: &Enter, window, cx| {
                palette.choose(palette.selected, window, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|_, _: &Escape, _, cx| {
                cx.emit(PaletteEvent::Closed);
                cx.stop_propagation();
            }))
            .child(dialog)
    }
}

impl Palette {
    fn results(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = cx.colors();
        if self.sections.is_empty() {
            return div()
                .p(px(16.))
                .child(note("No matches").color(colors.muted))
                .into_any_element();
        }
        let mut position = 0;
        let mut body = column()
            .id("palette-results")
            .max_h(px(RESULTS_HEIGHT))
            .overflow_y_scroll()
            .track_scroll(&self.scroll);
        for section in &self.sections {
            body = body.child(
                div()
                    .px(px(14.))
                    .pt(px(10.))
                    .child(label(section.group.title()).color(colors.muted)),
            );
            for &index in &section.hits {
                body = body.child(self.result_row(index, position, cx));
                position += 1;
            }
        }
        body.into_any_element()
    }

    fn result_row(&self, index: usize, position: usize, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let item = &self.items[index];
        let colors = cx.colors();
        let row = Row::new(("palette-result", position))
            .accessible_label(item.label.clone())
            .selected(position == self.selected)
            .on_click(cx.listener(move |palette, _, window, cx| palette.choose(position, window, cx)));
        let row = match item.method {
            Some(method) => row.child(MethodLabel::new(method.to_string()).in_column()),
            None => row.children(item.icon.map(|name| icon(name).color(colors.muted))),
        };
        row.child(code(item.label.clone()).truncate())
            .trailing(note(item.detail.clone()).color(colors.muted))
    }
}

fn build_items(state: &AppState, commands: &[Command], cx: &App) -> Vec<Item> {
    let mut items = Vec::new();
    if let Some(document) = state.active_document(cx) {
        let document = document.read(cx);
        items.extend(items::endpoint_items(document.outline()));
        let uses = uses::count_uses(document.spec().value());
        items.extend(items::schema_items(document.outline(), &uses));
    }
    items.extend(items::command_items(commands));
    items
}
