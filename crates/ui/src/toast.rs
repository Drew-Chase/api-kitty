use std::time::Duration;

use gpui_kit::{
    App, AppContext, Context, Entity, Global, InteractiveElement, IntoElement, ParentElement, Render, Role,
    SharedString, StatefulInteractiveElement, Styled, Task, Window, deferred, div, px,
};

use crate::{
    button::IconButton,
    icon::{Icon, icon},
    pixel::{PixelBox, PixelStyled},
    text::code,
    theme::{Colors, ThemeContext},
};

const PRIORITY: usize = 200;
const WIDTH: f32 = 380.;
const MOST_VISIBLE: usize = 4;
const SHOWN_FOR: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tone {
    Success,
    Info,
    Warning,
    Error,
}

impl Tone {
    fn icon(self) -> Icon {
        match self {
            Self::Success => Icon::Check,
            Self::Info => Icon::Paw,
            Self::Warning => Icon::Warn,
            Self::Error => Icon::Error,
        }
    }

    fn color(self, colors: &Colors) -> gpui_kit::Hsla {
        match self {
            Self::Success => colors.ok,
            Self::Info => colors.primary,
            Self::Warning => colors.client,
            Self::Error => colors.server,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Toast {
    message: SharedString,
    tone: Tone,
}

impl Toast {
    fn new(message: impl Into<SharedString>, tone: Tone) -> Self {
        Self {
            message: message.into(),
            tone,
        }
    }

    pub fn success(message: impl Into<SharedString>) -> Self {
        Self::new(message, Tone::Success)
    }

    pub fn info(message: impl Into<SharedString>) -> Self {
        Self::new(message, Tone::Info)
    }

    pub fn warning(message: impl Into<SharedString>) -> Self {
        Self::new(message, Tone::Warning)
    }

    pub fn error(message: impl Into<SharedString>) -> Self {
        Self::new(message, Tone::Error)
    }

    fn stays_until_closed(&self) -> bool {
        self.tone == Tone::Error
    }
}

struct Shown {
    id: usize,
    toast: Toast,
    _expiry: Option<Task<()>>,
}

#[derive(Default)]
struct ToastStack {
    shown: Vec<Shown>,
    next_id: usize,
}

struct GlobalToasts(Entity<ToastStack>);

impl Global for GlobalToasts {}

impl ToastStack {
    fn push(&mut self, toast: Toast, cx: &mut Context<Self>) {
        let id = self.next_id;
        self.next_id += 1;
        let expiry = (!toast.stays_until_closed()).then(|| {
            cx.spawn(async move |stack, cx| {
                cx.background_executor().timer(SHOWN_FOR).await;
                stack.update(cx, |stack, cx| stack.dismiss(id, cx)).ok();
            })
        });
        self.shown.push(Shown {
            id,
            toast,
            _expiry: expiry,
        });
        let excess = self.shown.len().saturating_sub(MOST_VISIBLE);
        self.shown.drain(..excess);
        cx.notify();
    }

    fn dismiss(&mut self, id: usize, cx: &mut Context<Self>) {
        self.shown.retain(|shown| shown.id != id);
        cx.notify();
    }
}

impl Render for ToastStack {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.colors();
        let toasts = self
            .shown
            .iter()
            .map(|Shown { id, toast, .. }| {
                let id = *id;
                div()
                    .id(("toast", id))
                    .role(Role::Status)
                    .aria_label(toast.message.clone())
                    .occlude()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .w(px(WIDTH))
                    .pl(px(12.))
                    .pr(px(6.))
                    .py(px(8.))
                    .text_color(colors.text)
                    .pixel_box(PixelBox::overlay(cx).with_border(toast.tone.color(colors)))
                    .child(icon(toast.tone.icon()).color(toast.tone.color(colors)))
                    .child(div().flex_1().min_w_0().child(code(toast.message.clone()).wrap()))
                    .child(
                        IconButton::new("dismiss", Icon::Close, "Dismiss")
                            .on_click(cx.listener(move |stack, _, _, cx| stack.dismiss(id, cx))),
                    )
            })
            .collect::<Vec<_>>();
        let viewport = window.viewport_size();
        deferred(
            gpui_kit::anchored().position(gpui_kit::point(px(0.), px(0.))).child(
                div()
                    .flex()
                    .flex_col()
                    .justify_end()
                    .items_end()
                    .gap(px(14.))
                    .w(viewport.width)
                    .h(viewport.height)
                    .pr(px(24.))
                    .pb(px(48.))
                    .children(toasts),
            ),
        )
        .with_priority(PRIORITY)
    }
}

pub(crate) fn init(cx: &mut App) {
    let stack = cx.new(|_| ToastStack::default());
    cx.set_global(GlobalToasts(stack));
}

pub fn show(toast: Toast, cx: &mut App) {
    let stack = cx.global::<GlobalToasts>().0.clone();
    stack.update(cx, |stack, cx| stack.push(toast, cx));
}

pub fn layer(cx: &App) -> impl IntoElement {
    cx.global::<GlobalToasts>().0.clone()
}
