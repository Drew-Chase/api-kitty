use std::ops::Range;
use std::rc::Rc;

use gpui_kit::{
    Context, Entity, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, ScrollStrategy, Styled,
    Subscription, UniformListScrollHandle, Window,
    component::input::{InputEvent, InputState},
    div, px, uniform_list,
};
use kitten_ui::{prelude::*, text_field::text_state};
use serde_json::Value;

use super::{EndpointEditorPanel, Section};
use crate::screens::endpoint_editor::edits::content::{SchemaHolder, set_schema};
use crate::screens::endpoint_editor::model::shorten;
use crate::screens::endpoint_editor::place::is_3_0;
use crate::screens::endpoint_editor::schema::{SchemaChoice, choose, is_list};

const LIST_HEIGHT: f32 = 306.;

pub(super) struct SchemaPicker {
    section: Section,
    holder: SchemaHolder,
    before: Option<Value>,
    search: Entity<InputState>,
    choices: Rc<[SchemaChoice]>,
    shown: Rc<[usize]>,
    highlighted: usize,
    as_list: bool,
    scroll: UniformListScrollHandle,
    _events: Subscription,
}

pub(super) fn matching(choices: &[SchemaChoice], search: &str) -> Rc<[usize]> {
    let search = search.trim().to_lowercase();
    let matches = |choice: &SchemaChoice| choice.name().to_lowercase().contains(&search);
    let found = choices.iter().enumerate().filter(|(_, choice)| matches(choice));
    found.map(|(index, _)| index).collect()
}

impl EndpointEditorPanel {
    pub(super) fn open_picker(
        &mut self,
        section: Section,
        holder: SchemaHolder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(snapshot) = self.snapshot(cx) else { return };
        let before = holder.read(&snapshot.document).cloned();
        let named = snapshot.outline.schemas.iter();
        let named = named.map(|schema| SchemaChoice::Named(schema.name.clone()));
        let choices: Rc<[SchemaChoice]> = SchemaChoice::TYPES.into_iter().chain(named).collect();
        let search = text_state("", "Find a type or schema", window, cx);
        let events = cx.subscribe_in(&search, window, |panel, _, event: &InputEvent, _, cx| match event {
            InputEvent::Change => panel.filter_choices(cx),
            InputEvent::PressEnter { .. } => panel.pick_highlighted(cx),
            _ => {}
        });
        let to_focus = search.clone();
        window.defer(cx, move |window, cx| {
            to_focus.update(cx, |state, cx| state.focus(window, cx));
        });
        self.picker = Some(SchemaPicker {
            section,
            holder,
            as_list: before.as_ref().is_some_and(is_list),
            before,
            search,
            shown: matching(&choices, ""),
            choices,
            highlighted: 0,
            scroll: UniformListScrollHandle::new(),
            _events: events,
        });
        cx.notify();
    }

    fn filter_choices(&mut self, cx: &mut Context<Self>) {
        if let Some(picker) = &mut self.picker {
            picker.shown = matching(&picker.choices, &picker.search.read(cx).value());
            picker.highlighted = 0;
            picker.scroll.scroll_to_item(0, ScrollStrategy::Top);
            cx.notify();
        }
    }

    fn move_highlight(&mut self, down: bool, cx: &mut Context<Self>) {
        if let Some(picker) = &mut self.picker {
            let last = picker.shown.len().saturating_sub(1);
            picker.highlighted = match down {
                true => (picker.highlighted + 1).min(last),
                false => picker.highlighted.saturating_sub(1),
            };
            picker
                .scroll
                .scroll_to_item(picker.highlighted, ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    fn pick_highlighted(&mut self, cx: &mut Context<Self>) {
        let highlighted = self.picker.as_ref().map(|picker| picker.highlighted);
        if let Some(index) = highlighted {
            self.pick(index, cx);
        }
    }

    fn pick(&mut self, index: usize, cx: &mut Context<Self>) {
        let is_known = |picker: &mut SchemaPicker| picker.shown.get(index).is_some();
        let (Some(picker), Some(snapshot)) = (self.picker.take_if(is_known), self.snapshot(cx)) else {
            return;
        };
        let choice = &picker.choices[picker.shown[index]];
        let after = choose(
            picker.before.as_ref(),
            choice,
            picker.as_list,
            is_3_0(&snapshot.document),
        );
        let (holder, before) = (picker.holder, picker.before);
        self.act(
            picker.section,
            move |spec, _| set_schema(spec, &holder, before.as_ref(), after),
            cx,
        );
        cx.notify();
    }

    pub(super) fn schema_picker(&self, _: &Window, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let picker = self.picker.as_ref()?;
        let is_inline = picker
            .before
            .as_ref()
            .is_some_and(|before| before.get("properties").is_some());
        let warning =
            is_inline.then(|| Notice::new(Icon::Warn, "This replaces the schema written here. You can undo it."));
        let as_list = Checkbox::new("as-list", picker.as_list)
            .label("A list of these")
            .on_change(cx.listener(|panel, on: &bool, _, cx| {
                if let Some(picker) = &mut panel.picker {
                    picker.as_list = *on;
                    cx.notify();
                }
            }));
        let list = uniform_list(
            "choices",
            picker.shown.len(),
            cx.processor(|panel, visible: Range<usize>, _, cx| {
                visible
                    .filter_map(|index| panel.choice_row(index, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .h(px(LIST_HEIGHT))
        .track_scroll(&picker.scroll);
        let nothing = picker.shown.is_empty().then(|| {
            let text = note("Nothing has that name.").color(cx.colors().muted);
            div().p(px(12.)).child(text)
        });
        let content = column()
            .gap(px(10.))
            .py(px(12.))
            .capture_key_down(cx.listener(|panel, event: &KeyDownEvent, _, cx| {
                let down = match event.keystroke.key.as_str() {
                    "down" => true,
                    "up" => false,
                    _ => return,
                };
                cx.stop_propagation();
                panel.move_highlight(down, cx);
            }))
            .child(
                column()
                    .px(px(12.))
                    .gap(px(10.))
                    .children(warning)
                    .child(
                        TextField::new(&picker.search)
                            .accessible_label("Find a type or schema")
                            .icon(Icon::Search),
                    )
                    .child(as_list),
            )
            .children(nothing)
            .child(list);
        let close = cx.listener(|panel, _: &(), _, cx| {
            panel.picker = None;
            cx.notify();
        });
        Some(
            Dialog::new("schema-picker", "Choose a schema")
                .width(460.)
                .on_close(close)
                .child(content),
        )
    }

    fn choice_row(&self, index: usize, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let picker = self.picker.as_ref()?;
        let choice = &picker.choices[*picker.shown.get(index)?];
        let glyph = match choice {
            SchemaChoice::Type(_) => Icon::Code,
            SchemaChoice::Named(_) => Icon::Braces,
        };
        let name = shorten(choice.name());
        Some(
            Row::new(("choice", index))
                .accessible_label(name.clone())
                .highlighted(index == picker.highlighted)
                .tab_stop(false)
                .child(icon(glyph))
                .child(div().flex_1().min_w_0().child(code(name).truncate()))
                .on_click(cx.listener(move |panel, _, _, cx| panel.pick(index, cx))),
        )
    }
}

#[cfg(test)]
#[path = "../../../../tests/screens/endpoint_editor/editor/picker.rs"]
mod tests;
