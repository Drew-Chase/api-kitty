use gpui_kit::{
    AnyElement, App, AppContext, Entity, Focusable, IntoElement, ParentElement, RenderOnce, SharedString, Styled,
    Window,
    component::input::{Input, InputContentType, InputState},
    div,
    prelude::FluentBuilder,
    px,
};

use crate::{
    button::FlatButton,
    fonts,
    icon::{Icon, icon},
    pixel::{CONTROL_HEIGHT, FocusRing, PixelBox, PixelStyled},
    text::{code, label, note},
    theme::ThemeContext,
};

pub fn text_state(
    value: impl Into<SharedString>,
    placeholder: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(value)
    })
}

pub fn password_state(
    value: impl Into<SharedString>,
    placeholder: impl Into<SharedString>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    cx.new(|cx| {
        InputState::new(window, cx)
            .masked(true)
            .placeholder(placeholder)
            .default_value(value)
    })
}

#[derive(IntoElement)]
pub struct TextField {
    state: Entity<InputState>,
    label: Option<SharedString>,
    icon: Option<Icon>,
    prefix: Option<SharedString>,
    suffix: Option<AnyElement>,
    invalid: bool,
    disabled: bool,
    read_only: bool,
    password: bool,
    bare: bool,
}

impl TextField {
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
            label: None,
            icon: None,
            prefix: None,
            suffix: None,
            invalid: false,
            disabled: false,
            read_only: false,
            password: false,
            bare: false,
        }
    }

    pub fn accessible_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn prefix(mut self, text: impl Into<SharedString>) -> Self {
        self.prefix = Some(text.into());
        self
    }

    pub fn suffix(mut self, element: impl IntoElement) -> Self {
        self.suffix = Some(element.into_any_element());
        self
    }

    pub fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn password(mut self) -> Self {
        self.password = true;
        self
    }

    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    fn input(&self, cx: &App) -> Input {
        Input::new(&self.state)
            .appearance(false)
            .bordered(false)
            .focus_bordered(false)
            .disabled(self.disabled)
            .readonly(self.read_only)
            .when_some(self.label.clone(), |input, label| input.aria_label(label))
            .when(self.password, |input| input.content_type(InputContentType::Password))
            .font_family(fonts::MONO)
            .text_size(px(13.))
            .text_color(if self.disabled {
                cx.colors().muted
            } else {
                cx.colors().text
            })
            .p_0()
            .h(px(20.))
    }
}

impl RenderOnce for TextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.colors();
        let focused = self.state.focus_handle(cx).is_focused(window) && !self.disabled;
        let border = match (self.invalid, focused) {
            (true, _) => colors.server,
            (false, true) => colors.accent,
            (false, false) => colors.control,
        };
        let input = self.input(cx);
        let reveal = self.password.then(|| reveal_button(&self.state, window, cx));
        let content = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .w_full()
            .min_w_0()
            .h(CONTROL_HEIGHT)
            .text_color(colors.text);
        let framed = if self.bare {
            content
                .relative()
                .children(FocusRing::Inside.when(focused, cx))
                .px(px(10.))
        } else {
            let pixel_box = if self.disabled {
                PixelBox::new(colors.panel, colors.border)
            } else {
                PixelBox::new(colors.sunken, border)
            };
            content
                .pixel_box(pixel_box)
                .children(FocusRing::Outside.when(focused, cx))
                .px(px(10.))
        };
        framed
            .children(self.icon.map(icon))
            .children(self.prefix.map(|text| code(text).color(colors.muted)))
            .child(div().flex_1().min_w_0().child(input))
            .children(reveal)
            .children(self.suffix)
    }
}

fn reveal_button(state: &Entity<InputState>, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    let masked = state.read(cx).presentation().is_masked();
    let (text, label) = if masked {
        ("Show", "Show value")
    } else {
        ("Hide", "Hide value")
    };
    let toggled = state.clone();
    FlatButton {
        id: ("reveal", state.entity_id()).into(),
        label: label.into(),
        selected: false,
        disabled: false,
        ink: None,
        has_tooltip: true,
    }
    .element(
        note(text).into_any_element(),
        Some(std::rc::Rc::new(move |_, window, cx| {
            toggled.update(cx, |state, cx| state.toggle_masked(window, cx));
        })),
        window,
        cx,
    )
    .px(px(4.))
    .h(px(22.))
}

#[derive(IntoElement)]
pub struct Field {
    title: SharedString,
    control: AnyElement,
    badge: Option<AnyElement>,
    hint: Option<SharedString>,
    error: Option<SharedString>,
}

impl Field {
    pub fn new(title: impl Into<SharedString>, control: impl IntoElement) -> Self {
        Self {
            title: title.into(),
            control: control.into_any_element(),
            badge: None,
            hint: None,
            error: None,
        }
    }

    pub fn badge(mut self, badge: impl IntoElement) -> Self {
        self.badge = Some(badge.into_any_element());
        self
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn error(mut self, error: Option<impl Into<SharedString>>) -> Self {
        self.error = error.map(Into::into);
        self
    }
}

impl RenderOnce for Field {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.colors();
        let message = match (self.error, self.hint) {
            (Some(error), _) => Some(note(error).wrap().color(colors.server)),
            (None, Some(hint)) => Some(note(hint).wrap().color(colors.muted)),
            (None, None) => None,
        };
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(px(4.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(20.))
                    .child(label(self.title).color(colors.muted))
                    .children(self.badge),
            )
            .child(self.control)
            .children(message)
    }
}
