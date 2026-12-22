use std::rc::Rc;

use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, div, prelude::FluentBuilder, px,
};

use crate::{
    control::{ChoiceGroup, Handler, Interactive},
    pixel::{FocusRing, PixelStyled},
    text::subheading,
    theme::ThemeContext,
};

const TAB_HEIGHT: f32 = 30.;

pub struct Tab {
    title: SharedString,
    count: Option<usize>,
}

impl Tab {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            count: None,
        }
    }

    pub fn count(mut self, count: usize) -> Self {
        self.count = (count > 0).then_some(count);
        self
    }
}

impl<T: Into<SharedString>> From<T> for Tab {
    fn from(title: T) -> Self {
        Self::new(title)
    }
}

#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    tabs: Vec<Tab>,
    selected: usize,
    on_select: Option<Handler<usize>>,
}

impl Tabs {
    pub fn new(id: impl Into<ElementId>, selected: usize) -> Self {
        Self {
            id: id.into(),
            tabs: Vec::new(),
            selected,
            on_select: None,
        }
    }

    pub fn tab(mut self, tab: impl Into<Tab>) -> Self {
        self.tabs.push(tab.into());
        self
    }

    pub fn on_select(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let group = ChoiceGroup::new(
            &self.id,
            self.tabs.len(),
            Some(self.selected),
            self.on_select,
            window,
            cx,
        );
        let tabs = self
            .tabs
            .into_iter()
            .enumerate()
            .map(|(index, tab)| tab_element(&group, index, tab, window, cx))
            .collect::<Vec<_>>();
        div()
            .id(self.id)
            .role(Role::TabList)
            .flex()
            .flex_none()
            .gap(px(4.))
            .px(px(10.))
            .overflow_hidden()
            .line_below(cx)
            .children(tabs)
    }
}

fn tab_element(group: &ChoiceGroup, index: usize, tab: Tab, window: &Window, cx: &App) -> impl IntoElement + use<> {
    let colors = cx.colors();
    let state = group.state(index);
    let is_selected = group.is_selected(index);
    let ink = if is_selected || state.is_hovered(cx) {
        colors.text
    } else {
        colors.muted
    };
    div()
        .id(group.id(index))
        .role(Role::Tab)
        .aria_label(tab.title.clone())
        .aria_selected(is_selected)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .h(px(TAB_HEIGHT))
        .px(px(8.))
        .cursor_pointer()
        .text_color(ink)
        .child(subheading(tab.title))
        .children(
            tab.count
                .map(|count| subheading(count.to_string()).color(colors.primary)),
        )
        .when(is_selected, |tab| {
            tab.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(2.))
                    .bg(colors.primary),
            )
        })
        .children(FocusRing::Inside.when(state.shows_focus(window, cx), cx))
        .track_pointer(state)
        .choice(group, index, cx)
        .test_support()
}
