use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::{
    button::IconButton,
    chip::required_mark,
    control::Handler,
    icon::Icon,
    table::{Column, row_frame},
    text::{code, label, note},
    theme::ThemeContext,
    toggle::Checkbox,
    tooltip::tooltip,
};

fn columns() -> [Column; 5] {
    [
        Column::fixed("", 40.),
        Column::share("Name", 1.),
        Column::share("Value", 1.),
        Column::share("From the spec", 1.),
        Column::fixed("", 44.),
    ]
}

#[derive(IntoElement)]
pub struct KeyValueHeader;

impl RenderOnce for KeyValueHeader {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let cells = columns().map(|column| column.padded_cell(label(column.title())));
        row_frame(cx).text_color(cx.colors().muted).children(cells)
    }
}

enum Name {
    Fixed(SharedString),
    Editable(AnyElement),
}

#[derive(IntoElement)]
pub struct KeyValueRow {
    id: ElementId,
    name: Name,
    value: AnyElement,
    kind: Option<SharedString>,
    note: Option<SharedString>,
    required: bool,
    enabled: bool,
    on_enable: Option<Handler<bool>>,
    on_remove: Option<Handler<ClickEvent>>,
}

impl KeyValueRow {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, value: impl IntoElement) -> Self {
        Self::with_name(id, Name::Fixed(name.into()), value)
    }

    pub fn editable(id: impl Into<ElementId>, name: impl IntoElement, value: impl IntoElement) -> Self {
        Self::with_name(id, Name::Editable(name.into_any_element()), value)
    }

    fn with_name(id: impl Into<ElementId>, name: Name, value: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            name,
            value: value.into_any_element(),
            kind: None,
            note: None,
            required: false,
            enabled: true,
            on_enable: None,
            on_remove: None,
        }
    }

    pub fn kind(mut self, kind: impl Into<SharedString>) -> Self {
        self.kind = Some(kind.into());
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn on_enable(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_enable = Some(Rc::new(handler));
        self
    }

    pub fn on_remove(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_remove = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for KeyValueRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.colors();
        let [enable, name, value, description, remove] = columns();
        let checkbox = self.on_enable.map(|handler| {
            Checkbox::new("enabled", self.enabled)
                .accessible_label("Send this value")
                .on_change(move |on, window, cx| handler(on, window, cx))
        });
        let name = match self.name {
            Name::Editable(field) => name.cell().child(div().flex_1().min_w_0().child(field)),
            Name::Fixed(text) => name.padded_cell(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(code(text).truncate())
                            .children(self.required.then(|| required_mark(cx))),
                    )
                    .children(self.kind.map(|kind| note(kind).truncate().color(colors.muted))),
            ),
        };
        let remove_button = self.on_remove.map(|handler| {
            IconButton::new("remove", Icon::Trash, "Remove")
                .on_click(move |event, window, cx| handler(event, window, cx))
        });
        row_frame(cx)
            .id(self.id)
            .py(px(4.))
            .hover(|row| row.bg(colors.hover.opacity(0.45)))
            .child(enable.padded_cell(div().children(checkbox)))
            .child(name)
            .child(value.cell().child(div().flex_1().min_w_0().child(self.value)))
            .children(
                self.note
                    .map(|text| description.padded_cell(description_note(text, cx))),
            )
            .child(remove.cell().pl(px(8.)).children(remove_button))
    }
}

fn description_note(text: SharedString, cx: &App) -> impl IntoElement + use<> {
    let content = note(text.clone()).truncate().color(cx.colors().muted);
    let cell = div().id("note").w_full().min_w_0().child(content);
    if text.is_empty() {
        cell
    } else {
        cell.tooltip(tooltip(text))
    }
}
