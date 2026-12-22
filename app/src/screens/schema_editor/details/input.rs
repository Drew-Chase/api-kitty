use gpui_kit::{
    App, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, SharedString, Styled,
    Subscription, Window,
    component::input::{IndentInline, InputEvent, InputState, OutdentInline, Textarea, TextareaState},
    div, px,
};
use kitten_ui::{pixel::FocusRing, prelude::*, text_field::text_state};

const MOST_ROWS: usize = 6;

#[derive(Clone)]
pub enum TextInput {
    Line(Entity<InputState>),
    Paragraph(Entity<TextareaState>),
}

impl TextInput {
    pub fn line(text: &str, placeholder: &'static str, window: &mut Window, cx: &mut App) -> Self {
        Self::Line(text_state(text.to_owned(), placeholder, window, cx))
    }

    pub fn paragraph(text: &str, placeholder: &'static str, window: &mut Window, cx: &mut App) -> Self {
        Self::Paragraph(cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, MOST_ROWS)
                .submit_on_enter(true)
                .placeholder(placeholder)
                .default_value(text.to_owned())
        }))
    }

    pub fn value(&self, cx: &App) -> SharedString {
        match self {
            Self::Line(state) => state.read(cx).value(),
            Self::Paragraph(state) => state.read(cx).value(),
        }
    }

    pub fn set_value(&self, text: &str, window: &mut Window, cx: &mut App) {
        let text = text.to_owned();
        match self {
            Self::Line(state) => state.update(cx, |state, cx| state.set_value(text, window, cx)),
            Self::Paragraph(state) => state.update(cx, |state, cx| state.set_value(text, window, cx)),
        }
    }

    pub fn focus_and_select(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Line(state) => state.update(cx, |state, cx| {
                state.focus(window, cx);
                state.select_all(window, cx);
            }),
            Self::Paragraph(state) => state.update(cx, |state, cx| state.focus(window, cx)),
        }
    }

    pub fn subscribe<V: 'static>(
        &self,
        window: &mut Window,
        cx: &mut Context<V>,
        handle: impl Fn(&mut V, &InputEvent, &mut Window, &mut Context<V>) + 'static,
    ) -> Subscription {
        match self {
            Self::Line(state) => cx.subscribe_in(state, window, move |view, _, event: &InputEvent, window, cx| {
                handle(view, event, window, cx);
            }),
            Self::Paragraph(state) => cx.subscribe_in(state, window, move |view, _, event: &InputEvent, window, cx| {
                handle(view, event, window, cx);
            }),
        }
    }
}

pub fn paragraph_box(
    state: &Entity<TextareaState>,
    label: &'static str,
    read_only: bool,
    is_wrong: bool,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let colors = cx.colors();
    let is_focused = state.read(cx).presentation().focus_handle().is_focused(window);
    let border = match (is_wrong, is_focused) {
        (true, _) => colors.server,
        (false, true) => colors.accent,
        (false, false) => colors.control,
    };
    div()
        .w_full()
        .min_w_0()
        .pixel_box(PixelBox::new(colors.sunken, border))
        .children(FocusRing::Outside.when(is_focused, cx))
        .capture_action(|_: &IndentInline, window, cx| {
            cx.stop_propagation();
            window.focus_next(cx);
        })
        .capture_action(|_: &OutdentInline, window, cx| {
            cx.stop_propagation();
            window.focus_prev(cx);
        })
        .child(
            Textarea::new(state)
                .appearance(false)
                .bordered(false)
                .readonly(read_only)
                .aria_label(label)
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(colors.text),
        )
}
