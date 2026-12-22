use std::rc::Rc;

use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Toggled, Window, div, prelude::FluentBuilder, px,
};

use crate::{
    control::{Handler, InteractionState, Interactive},
    icon::{Icon, icon},
    pixel::{FocusRing, PixelBox, PixelStyled},
    text::code,
    theme::{Colors, ThemeContext},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Check,
    Switch,
}

#[derive(IntoElement)]
struct Toggle {
    id: ElementId,
    shape: Shape,
    on: bool,
    label: Option<SharedString>,
    accessible_label: Option<SharedString>,
    disabled: bool,
    on_change: Option<Handler<bool>>,
}

macro_rules! toggle_control {
    ($name:ident, $shape:expr) => {
        #[derive(IntoElement)]
        pub struct $name(Toggle);

        impl $name {
            pub fn new(id: impl Into<ElementId>, on: bool) -> Self {
                Self(Toggle {
                    id: id.into(),
                    shape: $shape,
                    on,
                    label: None,
                    accessible_label: None,
                    disabled: false,
                    on_change: None,
                })
            }

            pub fn label(mut self, label: impl Into<SharedString>) -> Self {
                self.0.label = Some(label.into());
                self
            }

            pub fn accessible_label(mut self, label: impl Into<SharedString>) -> Self {
                self.0.accessible_label = Some(label.into());
                self
            }

            pub fn disabled(mut self, disabled: bool) -> Self {
                self.0.disabled = disabled;
                self
            }

            pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
                self.0.on_change = Some(Rc::new(handler));
                self
            }
        }

        impl RenderOnce for $name {
            fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
                self.0
            }
        }
    };
}

toggle_control!(Checkbox, Shape::Check);
toggle_control!(Switch, Shape::Switch);

impl Toggle {
    fn pixel_box(&self, colors: &Colors) -> PixelBox {
        match (self.disabled, self.on) {
            (true, _) => PixelBox::new(colors.panel, colors.border),
            (false, true) => PixelBox::new(colors.primary, colors.primary_shade),
            (false, false) => PixelBox::new(colors.sunken, colors.control),
        }
    }

    fn mark(&self, colors: &Colors) -> impl IntoElement + use<> {
        let ink = match (self.disabled, self.on) {
            (true, _) => colors.muted,
            (false, true) => colors.on_primary,
            (false, false) => colors.control,
        };
        let knob_left = if self.on { px(24.) } else { px(4.) };
        match self.shape {
            Shape::Check => div()
                .absolute()
                .top(px(2.))
                .left(px(2.))
                .children(self.on.then(|| icon(Icon::Check).color(ink))),
            Shape::Switch => div().absolute().top(px(4.)).left(knob_left).size(px(12.)).bg(ink),
        }
    }

    fn width(&self) -> f32 {
        match self.shape {
            Shape::Check => 20.,
            Shape::Switch => 40.,
        }
    }
}

impl RenderOnce for Toggle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.colors();
        let state = InteractionState::of(&self.id, window, cx);
        let frame = div()
            .flex_none()
            .w(px(self.width()))
            .h(px(20.))
            .pixel_box(self.pixel_box(colors))
            .child(self.mark(colors))
            .children(FocusRing::Outside.when(state.shows_focus(window, cx), cx));
        let role = match self.shape {
            Shape::Check => Role::CheckBox,
            Shape::Switch => Role::Switch,
        };
        let next = !self.on;
        div()
            .id(self.id)
            .role(role)
            .aria_toggled(if self.on { Toggled::True } else { Toggled::False })
            .when_some(self.accessible_label.or_else(|| self.label.clone()), |toggle, label| {
                toggle.aria_label(label)
            })
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .child(frame)
            .children(self.label.map(code))
            .when(self.disabled, |toggle| toggle.text_color(colors.muted))
            .when(!self.disabled, |toggle| {
                toggle
                    .cursor_pointer()
                    .focus_stop(&state, cx)
                    .when_some(self.on_change, |toggle, handler| {
                        toggle.on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            handler(&next, window, cx);
                        })
                    })
            })
            .test_support()
    }
}
