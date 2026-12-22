//! Sample panels. Each counts clicks, to prove a panel keeps its state when it moves.

use gpui_kit::{
    base::dock::{Panel, PanelEvent},
    prelude::*,
    *,
};

use crate::look::{button, c, code, icon, pixel_box, sized_ui, ui};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Endpoints,
    Book,
    Cat,
    Response,
    Docs,
    History,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Endpoints, Kind::Book, Kind::Cat, Kind::Response, Kind::Docs, Kind::History];

    pub fn name(self) -> &'static str {
        match self {
            Self::Endpoints => "endpoints",
            Self::Book => "book",
            Self::Cat => "cat",
            Self::Response => "response",
            Self::Docs => "docs",
            Self::History => "history",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Endpoints => "Endpoints",
            Self::Book => "Book a visit",
            Self::Cat => "Get a cat",
            Self::Response => "Response",
            Self::Docs => "Docs",
            Self::History => "History",
        }
    }

    pub fn mark(self, ink: Hsla, cx: &App) -> AnyElement {
        match self {
            Self::Endpoints => icon!("folder", ink).into_any_element(),
            Self::Book => method("POST", cx).into_any_element(),
            Self::Cat => method("GET", cx).into_any_element(),
            Self::Response => icon!("inbox", ink).into_any_element(),
            Self::Docs => icon!("file", ink).into_any_element(),
            Self::History => icon!("history", ink).into_any_element(),
        }
    }
}

fn method(name: &'static str, cx: &App) -> Div {
    code(name, c(cx, &name.to_lowercase())).text_size(px(12.)).font_weight(FontWeight::BOLD)
}

pub struct DemoPanel {
    pub kind: Kind,
    sent: usize,
    focus: FocusHandle,
}

impl DemoPanel {
    pub fn new(kind: Kind, cx: &mut Context<Self>) -> Self {
        Self { kind, sent: 0, focus: cx.focus_handle() }
    }
}

impl Panel for DemoPanel {
    fn panel_name(&self) -> &'static str {
        self.kind.name()
    }
}

impl EventEmitter<PanelEvent> for DemoPanel {}

impl Focusable for DemoPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

const BODY: &[(&str, &str, &str)] = &[
    ("{", "", ""),
    ("  \"catId\"", ": ", "\"cat_mochi\","),
    ("  \"guestName\"", ": ", "\"Robin\","),
    ("  \"durationMinutes\"", ": ", "45,"),
    ("  \"firstVisit\"", ": ", "true"),
    ("}", "", ""),
];

fn json(cx: &App) -> Div {
    let mut lines = div().flex().flex_col().flex_1().py(px(8.)).bg(c(cx, "sunken")).overflow_hidden();
    for (ix, (key, colon, value)) in BODY.iter().enumerate() {
        let value_color = match value.chars().next() {
            Some('"') => "synString",
            Some(ch) if ch.is_ascii_digit() => "synNumber",
            _ => "synBool",
        };
        let key_color = if colon.is_empty() { "muted" } else { "synKey" };
        lines = lines.child(
            div()
                .flex()
                .child(code(format!("{:>4}  ", ix + 1), c(cx, "muted")))
                .child(code(*key, c(cx, key_color)))
                .child(code(*colon, c(cx, "muted")))
                .child(code(*value, c(cx, value_color))),
        );
    }
    lines
}

impl Render for DemoPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (text, muted) = (c(cx, "text"), c(cx, "muted"));
        let page = div().size_full().flex().flex_col().overflow_hidden();
        match self.kind {
            Kind::Endpoints => {
                let row = |m: &'static str, path: &'static str, on: bool, cx: &App| {
                    div()
                        .relative()
                        .flex()
                        .flex_none()
                        .items_center()
                        .h(px(26.))
                        .pl(px(20.))
                        .when(on, |row| {
                            row.bg(c(cx, "selected")).child(div().absolute().left_0().top_0().bottom_0().w(px(4.)).bg(c(cx, "primary")))
                        })
                        .child(div().w(px(54.)).child(method(m, cx)))
                        .child(code(path, c(cx, "text")))
                };
                page.pt(px(6.))
                    .child(row("GET", "/cats", false, cx))
                    .child(row("PATCH", "/cats/{catId}", false, cx))
                    .child(row("DELETE", "/cats/{catId}", false, cx))
                    .child(row("GET", "/visits", false, cx))
                    .child(row("POST", "/visits", true, cx))
                    .child(row("PUT", "/visits/{visitId}", false, cx))
            }
            Kind::Book | Kind::Cat => page
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .gap(px(8.))
                        .p(px(8.))
                        .child(
                            div()
                                .relative()
                                .flex()
                                .flex_1()
                                .items_center()
                                .h(px(32.))
                                .px(px(10.))
                                .child(pixel_box(c(cx, "sunken"), c(cx, "control"), None))
                                .child(code(if self.kind == Kind::Book { "/visits" } else { "/cats/{catId}" }, text)),
                        )
                        .child(
                            button(if self.kind == Kind::Book { "send-book" } else { "send-cat" }, format!("Send ({})", self.sent), true, cx)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.sent += 1;
                                    cx.notify();
                                })),
                        ),
                )
                .child(json(cx)),
            Kind::Response => page
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(10.))
                        .h(px(48.))
                        .px(px(12.))
                        .child(code("201 Created", c(cx, "ok")).text_size(px(16.)).font_weight(FontWeight::BOLD))
                        .child(code("148 ms", muted)),
                )
                .child(json(cx)),
            Kind::Docs => page
                .p(px(12.))
                .gap(px(6.))
                .child(sized_ui("Book a visit", text, 22., cx))
                .child(code("Reserves time with one cat.", muted))
                .child(ui("Headers 2, Checks 3, error 500", text, cx)),
            Kind::History => page.p(px(12.)).gap(px(6.)).children(
                [("201", "ok", "/visits"), ("409", "client", "/visits"), ("500", "server", "/treats")].map(|(status, color, path)| {
                    div().flex().gap(px(20.)).child(code(status, c(cx, color)).font_weight(FontWeight::BOLD)).child(code(path, text))
                }),
            ),
        }
    }
}
