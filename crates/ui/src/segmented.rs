use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Toggled, Window, div, prelude::FluentBuilder, px,
};

use crate::{
    control::{ChoiceGroup, Handler, Interactive},
    pixel::{CONTROL_HEIGHT, FocusRing, PixelBox, PixelStyled},
    text::subheading,
    theme::{InterfaceFont, ThemeContext},
};

struct Preview {
    content: AnyElement,
    pixel_box: PixelBox,
}

pub struct Choice {
    label: SharedString,
    interface_font: Option<InterfaceFont>,
    preview: Option<Preview>,
}

impl Choice {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            interface_font: None,
            preview: None,
        }
    }

    pub fn in_font(mut self, interface_font: InterfaceFont) -> Self {
        self.interface_font = Some(interface_font);
        self
    }

    pub fn preview(mut self, content: impl IntoElement, pixel_box: PixelBox) -> Self {
        self.preview = Some(Preview {
            content: content.into_any_element(),
            pixel_box,
        });
        self
    }
}

impl<T: Into<SharedString>> From<T> for Choice {
    fn from(label: T) -> Self {
        Self::new(label)
    }
}

#[derive(IntoElement)]
pub struct SegmentedControl {
    id: ElementId,
    label: SharedString,
    choices: Vec<Choice>,
    selected: Option<usize>,
    on_select: Option<Handler<usize>>,
}

impl SegmentedControl {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, selected: Option<usize>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            choices: Vec::new(),
            selected,
            on_select: None,
        }
    }

    pub fn choice(mut self, choice: impl Into<Choice>) -> Self {
        self.choices.push(choice.into());
        self
    }

    pub fn on_select(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for SegmentedControl {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let group = ChoiceGroup::new(&self.id, self.choices.len(), self.selected, self.on_select, window, cx);
        let choices = self
            .choices
            .into_iter()
            .enumerate()
            .map(|(index, choice)| choice_element(&group, index, choice, window, cx))
            .collect::<Vec<_>>();
        div()
            .id(self.id)
            .role(Role::RadioGroup)
            .aria_label(self.label)
            .flex()
            .flex_none()
            .gap(px(12.))
            .children(choices)
    }
}

fn choice_element(
    group: &ChoiceGroup,
    index: usize,
    choice: Choice,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let colors = cx.colors();
    let state = group.state(index);
    let is_selected = group.is_selected(index);
    let frame = div()
        .id(group.id(index))
        .role(Role::RadioButton)
        .aria_label(choice.label.clone())
        .aria_toggled(if is_selected { Toggled::True } else { Toggled::False })
        .flex()
        .flex_none()
        .items_center()
        .cursor_pointer()
        .text_color(colors.text);
    let filled = match choice.preview {
        Some(Preview { content, pixel_box }) => {
            let pixel_box = if is_selected {
                pixel_box.with_border(colors.accent)
            } else {
                pixel_box
            };
            frame.pixel_box(pixel_box).child(content)
        }
        None => {
            let border = if is_selected { colors.accent } else { colors.control };
            let face = match (is_selected, state.is_hovered(cx)) {
                (true, _) => colors.selected,
                (false, true) => colors.hover,
                (false, false) => colors.raised,
            };
            frame
                .h(CONTROL_HEIGHT)
                .px(px(14.))
                .pb(px(2.))
                .pixel_box(PixelBox::new(face, border).raised(colors.border))
                .child(subheading(choice.label).when_some(choice.interface_font, |text, font| text.in_font(font)))
        }
    };
    filled
        .children(FocusRing::Outside.when(state.shows_focus(window, cx), cx))
        .track_pointer(state)
        .choice(group, index, cx)
        .test_support()
}
