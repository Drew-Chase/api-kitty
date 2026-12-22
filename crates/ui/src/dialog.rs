use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, ElementId, Entity, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Subscription, Window, anchored,
    base::FocusTrapElement, deferred, div, point, prelude::FluentBuilder, px,
};

use crate::{
    button::IconButton,
    control::Handler,
    icon::Icon,
    pixel::{PixelBox, PixelStyled, STROKE},
    text::subheading,
    theme::ThemeContext,
};

const PRIORITY: usize = 50;
const TOP_GAP: f32 = 110.;
const EDGE_GAP: f32 = 24.;
const HEADER_HEIGHT: f32 = 40.;

struct DialogState {
    focus: FocusHandle,
    focus_before: Option<FocusHandle>,
    _restore_focus: Option<Subscription>,
}

fn dialog_state(id: &ElementId, window: &mut Window, cx: &mut App) -> Entity<DialogState> {
    let state = window.use_keyed_state((id.clone(), "dialog"), cx, |window, cx| DialogState {
        focus: cx.focus_handle(),
        focus_before: window.focused(cx),
        _restore_focus: None,
    });
    if state.read(cx)._restore_focus.is_none() {
        let restore = window.observe_release(&state, cx, |state, window, cx| {
            if let Some(focus) = state.focus_before.take() {
                focus.focus(window, cx);
            }
        });
        state.update(cx, |state, _| state._restore_focus = Some(restore));
        let focus = state.read(cx).focus.clone();
        window.defer(cx, move |window, cx| {
            if !focus.contains_focused(window, cx) {
                focus.focus(window, cx);
            }
        });
    }
    state
}

#[derive(IntoElement)]
pub struct Dialog {
    id: ElementId,
    title: SharedString,
    has_header: bool,
    width: f32,
    children: Vec<AnyElement>,
    footer: Vec<AnyElement>,
    on_close: Option<Handler<()>>,
}

impl Dialog {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            has_header: true,
            width: 560.,
            children: Vec::new(),
            footer: Vec::new(),
            on_close: None,
        }
    }

    pub fn without_header(mut self) -> Self {
        self.has_header = false;
        self
    }

    pub fn width(mut self, pixels: f32) -> Self {
        self.width = pixels;
        self
    }

    pub fn footer(mut self, element: impl IntoElement) -> Self {
        self.footer.push(element.into_any_element());
        self
    }

    pub fn on_close(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for Dialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Dialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = cx.colors();
        let focus = dialog_state(&self.id, window, cx).read(cx).focus.clone();
        let viewport = window.viewport_size();
        let top_gap = px(TOP_GAP).min(viewport.height * 0.12);
        let close_button = self.on_close.clone().map(|handler| {
            IconButton::new("close", Icon::Close, "Close").on_click(move |_, window, cx| handler(&(), window, cx))
        });
        let header = self.has_header.then(|| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .h(px(HEADER_HEIGHT))
                .pl(px(14.))
                .pr(px(6.))
                .bg(colors.raised)
                .line_below(cx)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(subheading(self.title.clone()).truncate()),
                )
                .children(close_button)
        });
        let footer = (!self.footer.is_empty()).then(|| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .p(px(12.))
                .line_above(cx)
                .children(self.footer)
        });
        let panel = div()
            .id(self.id)
            .role(Role::Dialog)
            .aria_label(self.title)
            .occlude()
            .flex()
            .flex_col()
            .w(px(self.width))
            .max_w(viewport.width - px(EDGE_GAP * 2.))
            .max_h(viewport.height - top_gap - px(EDGE_GAP))
            .p(STROKE)
            .text_color(colors.text)
            .pixel_box(PixelBox::overlay(cx))
            .when_some(self.on_close, |panel, handler| {
                panel.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        handler(&(), window, cx);
                    }
                })
            })
            .children(header)
            .child(
                div()
                    .id("body")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(self.children),
            )
            .children(footer)
            .focus_trap("focus-trap", &focus);
        let scrim = div()
            .occlude()
            .flex()
            .justify_center()
            .items_start()
            .w(viewport.width)
            .h(viewport.height)
            .pt(top_gap)
            .bg(colors.shadow.opacity(0.72))
            .child(panel);
        deferred(anchored().position(point(px(0.), px(0.))).child(scrim)).with_priority(PRIORITY)
    }
}
