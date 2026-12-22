use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, ClickEvent, Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, div, prelude::FluentBuilder, px,
    relative,
};

use crate::{
    control::{Handler, InteractionState, Interactive},
    pixel::{FocusRing, PixelStyled},
    text::label,
    theme::ThemeContext,
};

const ROW_HEIGHT: f32 = 34.;

#[derive(Clone, Copy, Debug, PartialEq)]
enum ColumnWidth {
    Fixed(f32),
    Share(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    title: SharedString,
    width: ColumnWidth,
}

impl Column {
    pub fn fixed(title: impl Into<SharedString>, pixels: f32) -> Self {
        Self {
            title: title.into(),
            width: ColumnWidth::Fixed(pixels),
        }
    }

    pub fn share(title: impl Into<SharedString>, share: f32) -> Self {
        Self {
            title: title.into(),
            width: ColumnWidth::Share(share),
        }
    }

    pub(crate) fn title(&self) -> SharedString {
        self.title.clone()
    }

    pub(crate) fn padded_cell(&self, content: impl IntoElement) -> Div {
        self.cell().child(
            div()
                .flex()
                .items_center()
                .w_full()
                .min_w_0()
                .px(px(10.))
                .child(content),
        )
    }

    pub(crate) fn cell(&self) -> Div {
        let mut cell = div().flex().items_center().overflow_hidden();
        match self.width {
            ColumnWidth::Fixed(pixels) => cell.flex_none().w(px(pixels)),
            ColumnWidth::Share(share) => {
                cell.style().flex_grow = Some(share);
                cell.min_w_0().flex_basis(relative(0.))
            }
        }
    }
}

pub(crate) fn row_frame(cx: &App) -> Div {
    div()
        .flex()
        .flex_none()
        .w_full()
        .min_h(px(ROW_HEIGHT))
        .items_center()
        .line_below(cx)
}

#[derive(IntoElement)]
pub struct TableHeader {
    columns: Rc<[Column]>,
}

impl TableHeader {
    pub fn new(columns: Rc<[Column]>) -> Self {
        Self { columns }
    }
}

impl RenderOnce for TableHeader {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let cells = self
            .columns
            .iter()
            .map(|column| column.padded_cell(label(column.title())));
        row_frame(cx).text_color(cx.colors().muted).children(cells)
    }
}

#[derive(IntoElement)]
pub struct TableRow {
    id: ElementId,
    columns: Rc<[Column]>,
    cells: Vec<AnyElement>,
    selected: bool,
    on_click: Option<Handler<ClickEvent>>,
}

impl TableRow {
    pub fn new(id: impl Into<ElementId>, columns: Rc<[Column]>) -> Self {
        Self {
            id: id.into(),
            columns,
            cells: Vec::new(),
            selected: false,
            on_click: None,
        }
    }

    pub fn cell(mut self, content: impl IntoElement) -> Self {
        self.cells.push(content.into_any_element());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for TableRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.colors();
        let state = InteractionState::of(&self.id, window, cx);
        let cells = self
            .columns
            .iter()
            .zip(self.cells)
            .map(|(column, cell)| column.padded_cell(cell));
        row_frame(cx)
            .id(self.id)
            .role(Role::Row)
            .aria_selected(self.selected)
            .relative()
            .hover(|row| row.bg(colors.hover.opacity(0.45)))
            .when(self.selected, |row| row.bg(colors.selected))
            .selection_bar(self.selected, cx)
            .children(cells)
            .children(FocusRing::Inside.when(state.shows_focus(window, cx), cx))
            .when_some(self.on_click, |row, handler| {
                row.cursor_pointer()
                    .focus_stop(&state, cx)
                    .on_click(move |event, window, cx| handler(event, window, cx))
            })
            .test_support()
    }
}
