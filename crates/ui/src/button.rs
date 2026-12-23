use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, StatefulInteractiveElement, Styled, TestSupportExt, Window, div, prelude::FluentBuilder, px,
};

use crate::{
    control::{Handler, InteractionState, Interactive},
    icon::{Icon, icon},
    pixel::{CONTROL_HEIGHT, FocusRing, PixelBox, PixelStyled},
    text::{note, subheading},
    theme::{Colors, InterfaceFont, ThemeContext},
    tooltip::tooltip,
};

const ICON_BUTTON_SIZE: f32 = 28.;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Normal,
    Primary,
    Danger,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub hovered: bool,
    pub pressed: bool,
    pub focused: bool,
}

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    icon: Option<Icon>,
    shortcut: Option<SharedString>,
    tooltip: Option<SharedString>,
    interface_font: Option<InterfaceFont>,
    kind: Kind,
    disabled: bool,
    selected: bool,
    look: Option<Look>,
    on_click: Option<Handler<ClickEvent>>,
}

struct Paint {
    face: Hsla,
    border: Hsla,
    strip: Option<Hsla>,
    ink: Hsla,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            shortcut: None,
            tooltip: None,
            interface_font: None,
            kind: Kind::Normal,
            disabled: false,
            selected: false,
            look: None,
            on_click: None,
        }
    }

    pub fn primary(mut self) -> Self {
        self.kind = Kind::Primary;
        self
    }

    pub fn danger(mut self) -> Self {
        self.kind = Kind::Danger;
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn shortcut(mut self, keys: impl Into<SharedString>) -> Self {
        self.shortcut = Some(keys.into());
        self
    }

    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = Some(text.into());
        self
    }

    pub fn in_font(mut self, interface_font: InterfaceFont) -> Self {
        self.interface_font = Some(interface_font);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn look(mut self, look: Look) -> Self {
        self.look = Some(look);
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(std::rc::Rc::new(handler));
        self
    }

    fn paint(&self, hovered: bool, colors: &Colors) -> Paint {
        if self.disabled {
            return Paint {
                face: colors.panel,
                border: colors.border,
                strip: None,
                ink: colors.muted,
            };
        }
        let resting = if hovered { colors.hover } else { colors.raised };
        match (self.kind, self.selected) {
            (_, true) => Paint {
                face: colors.selected,
                border: colors.accent,
                strip: Some(colors.border),
                ink: colors.text,
            },
            (Kind::Normal, _) => Paint {
                face: resting,
                border: colors.control,
                strip: Some(colors.border),
                ink: colors.text,
            },
            (Kind::Danger, _) => Paint {
                face: resting,
                border: colors.delete,
                strip: Some(colors.border),
                ink: colors.delete,
            },
            (Kind::Primary, _) => Paint {
                face: colors.primary,
                border: colors.primary_shade,
                strip: Some(colors.primary_shade),
                ink: colors.on_primary,
            },
        }
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = InteractionState::of(&self.id, window, cx);
        let look = self.look.unwrap_or(Look {
            hovered: state.is_hovered(cx),
            pressed: state.is_pressed(cx),
            focused: state.shows_focus(window, cx),
        });
        let pressed = look.pressed && !self.disabled;
        let Paint {
            face,
            border,
            strip,
            ink,
        } = self.paint(look.hovered, cx.colors());
        let pixel_box = match strip {
            Some(strip) if pressed => PixelBox::new(face, border).pressed(strip),
            Some(strip) => PixelBox::new(face, border).raised(strip),
            None => PixelBox::new(face, border),
        };
        let mut text = subheading(self.label.clone());
        if let Some(interface_font) = self.interface_font {
            text = text.in_font(interface_font);
        }
        div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.label)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .h(CONTROL_HEIGHT)
            .px(px(14.))
            .map(|button| if pressed { button.pt(px(2.)) } else { button.pb(px(2.)) })
            .text_color(ink)
            .pixel_box(pixel_box)
            .children(self.icon.map(icon))
            .child(text)
            .children(self.shortcut.map(|keys| note(keys).color(cx.colors().muted)))
            .children(FocusRing::Outside.when(look.focused, cx))
            .when(!self.disabled, |button| {
                button
                    .cursor_pointer()
                    .track_pointer(&state)
                    .focus_stop(&state, cx)
                    .when_some(self.on_click, |button, handler| {
                        button.on_click(move |event, window, cx| {
                            cx.stop_propagation();
                            handler(event, window, cx);
                        })
                    })
            })
            .when_some(self.tooltip, |button, text| button.tooltip(tooltip(text)))
            .test_support()
    }
}

#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    icon: Icon,
    label: SharedString,
    selected: bool,
    disabled: bool,
    color: Option<Hsla>,
    on_click: Option<Handler<ClickEvent>>,
}

impl IconButton {
    pub fn new(id: impl Into<ElementId>, icon: Icon, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
            selected: false,
            disabled: false,
            color: None,
            on_click: None,
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(std::rc::Rc::new(handler));
        self
    }
}

impl RenderOnce for IconButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let glyph = icon(self.icon).into_any_element();
        FlatButton {
            id: self.id,
            label: self.label,
            selected: self.selected,
            disabled: self.disabled,
            ink: self.color,
            has_tooltip: true,
        }
        .element(glyph, self.on_click, window, cx)
        .size(px(ICON_BUTTON_SIZE))
    }
}

pub(crate) struct FlatButton {
    pub(crate) id: ElementId,
    pub(crate) label: SharedString,
    pub(crate) selected: bool,
    pub(crate) disabled: bool,
    pub(crate) ink: Option<Hsla>,
    pub(crate) has_tooltip: bool,
}

impl FlatButton {
    pub(crate) fn element(
        self,
        content: AnyElement,
        on_click: Option<Handler<ClickEvent>>,
        window: &mut Window,
        cx: &mut App,
    ) -> gpui_kit::base::ObservedElement<gpui_kit::Stateful<gpui_kit::Div>> {
        let colors = cx.colors();
        let state = InteractionState::of(&self.id, window, cx);
        let hovered = state.is_hovered(cx) && !self.disabled;
        let ink = match (self.selected, hovered) {
            (true, _) => colors.primary,
            (false, true) => self.ink.unwrap_or(colors.text),
            (false, false) => self.ink.unwrap_or(colors.muted),
        };
        div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.label.clone())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .text_color(ink)
            .when(hovered, |button| button.bg(colors.hover))
            .when(self.selected, |button| button.bg(colors.selected))
            .when(self.disabled, |button| button.opacity(0.4))
            .child(content)
            .children(FocusRing::Inside.when(state.shows_focus(window, cx), cx))
            .track_pointer(&state)
            .when(self.has_tooltip, |button| button.tooltip(tooltip(self.label)))
            .when(!self.disabled, |button| {
                button
                    .cursor_pointer()
                    .focus_stop(&state, cx)
                    .when_some(on_click, |button, handler| {
                        button.on_click(move |event, window, cx| {
                            cx.stop_propagation();
                            handler(event, window, cx);
                        })
                    })
            })
            .test_support()
    }
}
