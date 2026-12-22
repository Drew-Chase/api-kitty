use std::ops::Range;

use gpui_kit::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Role, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Window,
    component::scroll::{ScrollableElement, ScrollbarAxis},
    div,
    prelude::FluentBuilder,
    px, uniform_list,
};
use kitten_ui::pixel::FocusRing;
use kitten_ui::prelude::*;
use serde_json::Value;

use super::SchemaPanel;
use crate::screens::schema_editor::edit::version_of;
use crate::screens::schema_editor::model::clip;
use crate::screens::schema_editor::model::kind::{Kind, Shape, kind_of};
use crate::screens::schema_editor::model::label::type_label;
use crate::screens::schema_editor::model::link::linked_schema;
use crate::screens::schema_editor::model::summary::summary;
use crate::screens::schema_editor::model::tree::PropertyRow;

const ROW_HEIGHT: f32 = 36.;
const FEWEST_VISIBLE: usize = 4;
const INDENT: f32 = 20.;

impl SchemaPanel {
    pub(super) fn property_list(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let list = uniform_list(
            "properties",
            self.rows.len(),
            cx.processor(|panel, rows: Range<usize>, window, cx| {
                rows.map(|row| panel.property_row(row, window, cx)).collect::<Vec<_>>()
            }),
        )
        .size_full()
        .track_scroll(&self.scroll);
        let height = |rows: usize| px(rows as f32 * ROW_HEIGHT);
        let shows_focus = self.shows_list_focus(window) && self.selected_row().is_none();
        div()
            .id("property-list")
            .role(Role::List)
            .aria_label("Properties")
            .relative()
            .w_full()
            .h(height(self.rows.len()))
            .min_h(height(self.rows.len().min(FEWEST_VISIBLE)))
            .flex_shrink_1()
            .track_focus(&self.focus.clone().tab_index(0).tab_stop(true))
            .on_key_down(cx.listener(Self::on_list_key))
            .child(list)
            .scrollbar(&self.scroll, ScrollbarAxis::Vertical)
            .children(FocusRing::Inside.when(shows_focus, cx))
            .into_any_element()
    }

    fn shows_list_focus(&self, window: &Window) -> bool {
        self.focus.is_focused(window) && window.last_input_was_keyboard()
    }

    fn selected_row(&self) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        self.rows.iter().position(|row| row.pointer == *selected)
    }

    fn on_list_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(window) {
            return;
        }
        let Some(last) = self.rows.len().checked_sub(1) else {
            return;
        };
        let current = self.selected_row();
        let selected = current.and_then(|row| self.rows.get(row)).cloned();
        let target = match (event.keystroke.key.as_str(), selected) {
            ("up", _) => current.map_or(last, |row| row.saturating_sub(1)),
            ("down", _) => current.map_or(0, |row| (row + 1).min(last)),
            ("home", _) => 0,
            ("end", _) => last,
            ("right", Some(row)) if row.is_open == Some(false) => return self.toggle_row(&row.pointer, cx),
            ("left", Some(row)) if row.is_open == Some(true) => return self.toggle_row(&row.pointer, cx),
            ("f2" | "enter", Some(row)) => return self.rename(row.pointer, window, cx),
            ("delete" | "backspace", Some(row)) => return self.remove(row.pointer, cx),
            ("space", Some(row)) if self.can_edit() => return self.require(row.pointer, !row.is_required, cx),
            ("escape", Some(_)) => return self.select(None, window, cx),
            _ => return,
        };
        cx.stop_propagation();
        let target = self.rows.get(target).map(|row| row.pointer.clone());
        self.select(target, window, cx);
        self.scroll_to_selected();
    }

    fn property_row(&self, index: usize, window: &Window, cx: &Context<Self>) -> AnyElement {
        let Some(row) = self.rows.get(index) else {
            return div().into_any_element();
        };
        let colors = cx.colors();
        let schema = self.value(&row.pointer).unwrap_or(&Value::Null);
        let version = self.snapshot.as_ref().map(|snapshot| version_of(&snapshot.document));
        let rules = version.map(|version| summary(schema, version)).unwrap_or_default();
        let name = clip(&row.name);
        let is_selected = self.selected.as_ref() == Some(&row.pointer);
        let shows_focus = is_selected && self.shows_list_focus(window);
        let pointer = row.pointer.clone();
        let spoken = format!("{name}, {}", type_label(schema));
        let text = |content: String, muted: bool| {
            let content = code(content).truncate();
            if muted {
                content.color(colors.muted)
            } else {
                content.bold()
            }
        };
        div()
            .id(("property", index))
            .role(Role::ListItem)
            .aria_label(SharedString::from(spoken))
            .aria_selected(is_selected)
            .relative()
            .flex()
            .items_center()
            .w_full()
            .h(px(ROW_HEIGHT))
            .pl(px(10. + INDENT * row.depth as f32))
            .pr(px(10.))
            .line_below(cx)
            .cursor_pointer()
            .map(|row| {
                if is_selected {
                    row.bg(colors.selected)
                } else {
                    row.hover(|row| row.bg(colors.hover))
                }
            })
            .child(self.row_icon(index, row, schema, cx))
            .child(cell((161. - INDENT * row.depth as f32).max(61.), 1.).child(text(name.clone(), false)))
            .child(cell(137., 1.).child(self.type_cell(index, schema, cx)))
            .child(self.required_cell(index, row, &name, cx))
            .child(cell(203., 2.).child(text(rules, true)))
            .child(self.row_menu(index, row, &name, cx))
            .children(FocusRing::Inside.when(shows_focus, cx))
            .on_click(cx.listener(move |panel, _, window, cx| {
                panel.focus.focus(window, cx);
                panel.select(Some(pointer.clone()), window, cx);
            }))
            .test_support()
            .into_any_element()
    }

    fn row_icon(&self, index: usize, row: &PropertyRow, schema: &Value, cx: &Context<Self>) -> AnyElement {
        let slot = div().flex().flex_none().items_center().w(px(32.));
        let Some(is_open) = row.is_open else {
            return slot
                .pl(px(1.))
                .child(icon(icon_for(schema)).color(cx.colors().muted))
                .into_any_element();
        };
        let (glyph, action) = if is_open {
            (Icon::Down, "Hide")
        } else {
            (Icon::Right, "Show")
        };
        let pointer = row.pointer.clone();
        let label = format!("{action} the properties of {}", clip(&row.name));
        let button = IconButton::new(("open", index), glyph, label)
            .on_click(cx.listener(move |panel, _, _, cx| panel.toggle_row(&pointer, cx)));
        slot.child(div().ml(px(-6.)).child(button)).into_any_element()
    }

    fn type_cell(&self, index: usize, schema: &Value, cx: &Context<Self>) -> AnyElement {
        let label = type_label(schema);
        let color = cx.colors().syn_key;
        let linked = match Shape::of(schema) {
            Shape::Link(reference) => linked_schema(reference),
            _ => None,
        };
        let is_known = |name: &String| {
            let snapshot = self.snapshot.as_ref();
            snapshot.is_some_and(|snapshot| snapshot.outline.schema(name).is_some())
        };
        let Some(name) = linked.filter(is_known) else {
            return code(label).truncate().color(color).into_any_element();
        };
        div()
            .id(("follow", index))
            .role(Role::Link)
            .aria_label(SharedString::from(format!("Open {label}")))
            .min_w_0()
            .tab_index(0)
            .focus_visible(|link| link.bg(cx.colors().hover))
            .cursor_pointer()
            .child(code(label).truncate().underlined().color(color))
            .on_click(cx.listener(move |panel, _, _, cx| {
                cx.stop_propagation();
                panel.open_schema(&name, cx);
            }))
            .test_support()
            .into_any_element()
    }

    fn required_cell(&self, index: usize, row: &PropertyRow, name: &str, cx: &Context<Self>) -> AnyElement {
        let pointer = row.pointer.clone();
        let checkbox = Checkbox::new(("required", index), row.is_required)
            .accessible_label(format!("{name} is required"))
            .disabled(!self.can_edit())
            .on_change(cx.listener(move |panel, on: &bool, _, cx| panel.require(pointer.clone(), *on, cx)));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .w(px(84.))
            .child(checkbox)
            .child(note("req").color(cx.colors().muted))
            .into_any_element()
    }

    fn row_menu(&self, index: usize, row: &PropertyRow, name: &str, cx: &Context<Self>) -> AnyElement {
        let is_locked = !self.can_edit();
        let action = |run: fn(&mut Self, kitten_spec::Pointer, &mut Window, &mut Context<Self>)| {
            let (panel, pointer) = (cx.weak_entity(), row.pointer.clone());
            move |_: &(), window: &mut Window, cx: &mut gpui_kit::App| {
                let _ = panel.update(cx, |panel, cx| run(panel, pointer.clone(), window, cx));
            }
        };
        let mut menu = Menu::new().item(
            MenuItem::new("Rename")
                .icon(Icon::Pencil)
                .disabled(is_locked)
                .on_select(action(Self::rename)),
        );
        if self.home_of(&row.pointer).is_some() {
            let add = action(|panel, at, window, cx| {
                if let Some(home) = panel.home_of(&at) {
                    panel.add_property(home, window, cx);
                }
            });
            menu = menu.item(
                MenuItem::new("Add property inside")
                    .icon(Icon::Plus)
                    .disabled(is_locked)
                    .on_select(add),
            );
        }
        let menu = menu
            .item(
                MenuItem::new("Show in source")
                    .icon(Icon::Code)
                    .on_select(action(|panel, at, _, cx| panel.reveal(at, cx))),
            )
            .separator()
            .item(
                MenuItem::new("Remove")
                    .icon(Icon::Trash)
                    .danger()
                    .disabled(is_locked)
                    .on_select(action(|panel, at, _, cx| panel.remove(at, cx))),
            );
        MenuButton::icon(("property-menu", index), Icon::More, format!("More for {name}"))
            .menu(menu)
            .into_any_element()
    }
}

fn cell(width: f32, share: f32) -> Div {
    let mut cell = div().min_w_0().overflow_hidden().pr(px(8.)).flex_basis(px(width));
    cell.style().flex_grow = Some(share);
    cell.style().flex_shrink = Some(1.);
    cell
}

fn icon_for(schema: &Value) -> Icon {
    match Shape::of(schema) {
        Shape::Link(_) => Icon::Link,
        Shape::Described(schema) => match kind_of(schema) {
            Some(Kind::Array) => Icon::Copy,
            Some(Kind::Object) => Icon::Braces,
            _ => Icon::Tag,
        },
        _ => Icon::Tag,
    }
}
