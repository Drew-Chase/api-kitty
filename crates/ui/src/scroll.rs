use gpui_kit::{
    Div, ElementId,
    component::scroll::{Scrollable, ScrollableElement},
    div,
};

pub fn vertical(id: impl Into<ElementId>) -> Scrollable<Div> {
    div().overflow_y_scrollbar().id(id)
}

pub fn horizontal(id: impl Into<ElementId>) -> Scrollable<Div> {
    div().overflow_x_scrollbar().id(id)
}

pub fn both(id: impl Into<ElementId>) -> Scrollable<Div> {
    div().overflow_scrollbar().id(id)
}
