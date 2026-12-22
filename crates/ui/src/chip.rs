use std::rc::Rc;

use gpui_kit::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px,
};

use crate::{
    control::{Handler, InteractionState, Interactive},
    icon::{Icon, icon},
    pixel::{FocusRing, PixelBox, PixelStyled},
    text::{Text, note},
    theme::{Colors, ThemeContext},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Neutral,
    InSpec,
    LocalOnly,
}

impl Tone {
    fn pixel_box(self, colors: &Colors) -> PixelBox {
        match self {
            Self::Neutral => PixelBox::new(colors.raised, colors.border),
            Self::InSpec => PixelBox::new(colors.raised, colors.primary),
            Self::LocalOnly => PixelBox::new(colors.accent_soft, colors.accent),
        }
    }
}

#[derive(IntoElement)]
pub struct Chip {
    text: SharedString,
    icon: Option<Icon>,
    tone: Tone,
    action: Option<(ElementId, Handler<ClickEvent>)>,
}

impl Chip {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            icon: None,
            tone: Tone::Neutral,
            action: None,
        }
    }

    pub fn in_spec() -> Self {
        Self::new("In spec").highlighted().icon(Icon::File)
    }

    pub fn local_only() -> Self {
        Self {
            tone: Tone::LocalOnly,
            ..Self::new("Local only").icon(Icon::Device)
        }
    }

    pub fn highlighted(mut self) -> Self {
        self.tone = Tone::InSpec;
        self
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn on_click(
        mut self,
        id: impl Into<ElementId>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((id.into(), Rc::new(handler)));
        self
    }

    pub fn on_remove(
        self,
        id: impl Into<ElementId>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.icon(Icon::Close).on_click(id, handler)
    }

    fn accessible_label(&self) -> SharedString {
        match self.icon {
            Some(Icon::Close) => format!("Remove {}", self.text).into(),
            _ => self.text.clone(),
        }
    }
}

impl RenderOnce for Chip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.colors();
        let label = self.accessible_label();
        let frame = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .h(px(24.))
            .px(px(8.))
            .text_color(colors.text)
            .pixel_box(self.tone.pixel_box(colors))
            .children(self.icon.map(icon))
            .child(note(self.text));
        let Some((id, handler)) = self.action else {
            return frame.into_any_element();
        };
        let state = InteractionState::of(&id, window, cx);
        frame
            .children(FocusRing::Outside.when(state.shows_focus(window, cx), cx))
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .cursor_pointer()
            .hover(|chip| chip.opacity(0.85))
            .focus_stop(&state, cx)
            .on_click(move |event, window, cx| {
                cx.stop_propagation();
                handler(event, window, cx);
            })
            .test_support()
            .into_any_element()
    }
}

pub fn required_mark(cx: &App) -> Text {
    note("required").color(cx.colors().accent)
}
