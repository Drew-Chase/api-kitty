use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, div, prelude::FluentBuilder, px,
};

use crate::{
    control::{Handler, InteractionState, Interactive},
    icon::{Icon, icon},
    pixel::{FocusRing, PixelStyled},
    text::{note, subheading},
    theme::ThemeContext,
};

const COMPACT_HEIGHT: f32 = 26.;
const BRANCH_HEIGHT: f32 = 30.;
const REGULAR_HEIGHT: f32 = 34.;
const INDENT: f32 = 20.;

#[derive(IntoElement)]
pub struct Row {
    id: ElementId,
    label: Option<SharedString>,
    height: f32,
    padding_left: f32,
    selected: bool,
    highlighted: bool,
    disabled: bool,
    tab_stop: bool,
    expanded: Option<bool>,
    children: Vec<AnyElement>,
    trailing: Vec<AnyElement>,
    on_click: Option<Handler<ClickEvent>>,
}

impl Row {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            height: REGULAR_HEIGHT,
            padding_left: 14.,
            selected: false,
            highlighted: false,
            disabled: false,
            tab_stop: true,
            expanded: None,
            children: Vec::new(),
            trailing: Vec::new(),
            on_click: None,
        }
    }

    pub fn tree(id: impl Into<ElementId>, depth: usize) -> Self {
        Self {
            height: COMPACT_HEIGHT,
            padding_left: 8. + INDENT * depth as f32,
            ..Self::new(id)
        }
    }

    pub fn accessible_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn highlighted(mut self, highlighted: bool) -> Self {
        self.highlighted = highlighted;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing.push(element.into_any_element());
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for Row {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Row {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.colors();
        let state = InteractionState::of(&self.id, window, cx);
        let interactive = self.on_click.is_some() && !self.disabled;
        let hovered = self.highlighted || (interactive && state.is_hovered(cx));
        let focus = state.focus(cx).tab_index(0).tab_stop(self.tab_stop);
        div()
            .id(self.id)
            .role(if self.expanded.is_some() {
                Role::TreeItem
            } else {
                Role::ListItem
            })
            .when_some(self.label, |row, label| row.aria_label(label))
            .when_some(self.expanded, |row, expanded| row.aria_expanded(expanded))
            .aria_selected(self.selected)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .w_full()
            .h(px(self.height))
            .pl(px(self.padding_left))
            .pr(px(12.))
            .text_color(if self.disabled { colors.muted } else { colors.text })
            .when(hovered, |row| row.bg(colors.hover))
            .when(self.selected, |row| row.bg(colors.selected))
            .selection_bar(self.selected, cx)
            .children(self.children)
            .when(!self.trailing.is_empty(), |row| {
                row.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .flex_none()
                        .ml_auto()
                        .children(self.trailing),
                )
            })
            .children(FocusRing::Inside.when(state.shows_focus(window, cx), cx))
            .when_some(self.on_click.filter(|_| interactive), |row, handler| {
                row.cursor_pointer()
                    .track_pointer(&state)
                    .track_focus(&focus)
                    .on_click(move |event, window, cx| handler(event, window, cx))
            })
            .test_support()
    }
}

#[derive(IntoElement)]
pub struct BranchRow {
    row: Row,
    title: SharedString,
    expanded: bool,
    count: Option<usize>,
}

impl BranchRow {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, expanded: bool) -> Self {
        let title = title.into();
        let row = Row {
            height: BRANCH_HEIGHT,
            expanded: Some(expanded),
            label: Some(title.clone()),
            ..Row::tree(id, 0)
        };
        Self {
            row,
            title,
            expanded,
            count: None,
        }
    }

    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    pub fn trailing(mut self, element: impl IntoElement) -> Self {
        self.row = self.row.trailing(element);
        self
    }

    pub fn tab_stop(mut self, is_tab_stop: bool) -> Self {
        self.row = self.row.tab_stop(is_tab_stop);
        self
    }

    pub fn on_toggle(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.row = self.row.on_click(handler);
        self
    }
}

impl RenderOnce for BranchRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let caret = if self.expanded { Icon::Down } else { Icon::Right };
        let row = self
            .row
            .child(icon(caret))
            .child(div().flex_1().min_w_0().child(subheading(self.title).truncate()));
        match self.count {
            Some(count) => row.trailing(note(count.to_string()).color(cx.colors().muted)),
            None => row,
        }
    }
}
