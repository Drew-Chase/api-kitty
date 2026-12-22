use gpui_kit::{
    App, Context, Div, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Window,
    component::input::InputState, div, px,
};
use kitten_ui::{
    button::Look,
    prelude::*,
    text_field::{password_state, text_state},
};

pub struct Controls {
    follow: bool,
    verify: bool,
    motion: bool,
    choice: usize,
    tab: usize,
    server: Option<usize>,
    method: Option<usize>,
    name: Entity<InputState>,
    search: Entity<InputState>,
    wrong: Entity<InputState>,
    token: Entity<InputState>,
    fixed: Entity<InputState>,
}

impl Controls {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            follow: true,
            verify: false,
            motion: true,
            choice: 0,
            tab: 0,
            server: Some(0),
            method: Some(1),
            name: text_state("Whisker Cafe API", "Name", window, cx),
            search: text_state("", "Filter endpoints", window, cx),
            wrong: text_state("orders", "Path", window, cx),
            token: password_state("meow-secret", "Not set", window, cx),
            fixed: text_state("Read only here", "", window, cx),
        }
    }

    fn toggles(&self, cx: &mut Context<Self>) -> Div {
        line()
            .gap(px(24.))
            .child(
                Checkbox::new("follow", self.follow)
                    .label("Follow redirects")
                    .on_change(cx.listener(|view, on: &bool, _, cx| {
                        view.follow = *on;
                        cx.notify();
                    })),
            )
            .child(
                Checkbox::new("verify", self.verify)
                    .label("Verify TLS")
                    .on_change(cx.listener(|view, on: &bool, _, cx| {
                        view.verify = *on;
                        cx.notify();
                    })),
            )
            .child(Checkbox::new("checkbox-off", true).label("Disabled").disabled(true))
            .child(
                Switch::new("switch", self.motion)
                    .label("Wrap lines")
                    .on_change(cx.listener(|view, on: &bool, _, cx| {
                        view.motion = *on;
                        cx.notify();
                    })),
            )
            .child(Switch::new("switch-off", false).label("Disabled").disabled(true))
    }

    fn choices(&self, cx: &mut Context<Self>) -> Div {
        let colors = cx.colors();
        let methods = ["GET", "POST", "PUT", "PATCH", "DELETE"];
        line()
            .gap(px(24.))
            .child(
                SegmentedControl::new("choice", "Body type", Some(self.choice))
                    .choice("JSON")
                    .choice("Form")
                    .choice("None")
                    .on_select(cx.listener(|view, index: &usize, _, cx| {
                        view.choice = *index;
                        cx.notify();
                    })),
            )
            .child(
                Select::new("server", "Server", self.server)
                    .options(["https://api.whisker.cafe", "http://localhost:8080"])
                    .icon(Icon::Globe)
                    .width(px(280.))
                    .on_select(cx.listener(|view, index: &usize, _, cx| {
                        view.server = Some(*index);
                        cx.notify();
                    })),
            )
            .child(
                Select::new("method", "Method", self.method)
                    .options(
                        methods.map(|method| {
                            SelectOption::new(method).color(kitten_ui::method::method_color(method, colors))
                        }),
                    )
                    .width(px(120.))
                    .on_select(cx.listener(|view, index: &usize, _, cx| {
                        view.method = Some(*index);
                        cx.notify();
                    })),
            )
            .child(
                Select::new("disabled-select", "Disabled", None)
                    .disabled(true)
                    .width(px(120.)),
            )
    }

    fn tabs(&self, cx: &mut Context<Self>) -> Tabs {
        Tabs::new("tabs", self.tab)
            .tab(Tab::new("Params").count(2))
            .tab(Tab::new("Headers").count(3))
            .tab("Body")
            .tab("Auth")
            .on_select(cx.listener(|view, index: &usize, _, cx| {
                view.tab = *index;
                cx.notify();
            }))
    }

    fn fields(&self) -> Div {
        div()
            .flex()
            .gap(px(20.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Field::new("Name", TextField::new(&self.name)).hint("Shown in the docs")),
            )
            .child(div().flex_1().min_w_0().child(
                Field::new("Path", TextField::new(&self.wrong).invalid(true)).error(Some("A path starts with a slash")),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Field::new("Token", TextField::new(&self.token).password()).badge(Chip::local_only())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Field::new("Filter", TextField::new(&self.search).icon(Icon::Search)))
                    .child(div().h(px(8.)))
                    .child(TextField::new(&self.fixed).disabled(true)),
            )
    }
}

fn buttons() -> Div {
    line()
        .gap(px(16.))
        .child(
            Button::new("send", "Send")
                .primary()
                .icon(Icon::Send)
                .tooltip("Send the request"),
        )
        .child(Button::new("save", "Save").icon(Icon::Save).shortcut("Ctrl+S"))
        .child(Button::new("delete", "Delete").danger().icon(Icon::Trash))
        .child(Button::new("disabled", "Disabled").disabled(true))
        .child(IconButton::new("copy", Icon::Copy, "Copy as curl"))
        .child(IconButton::new("pinned", Icon::Tag, "Tagged").selected(true))
        .child(IconButton::new("no-reset", Icon::Reset, "Nothing to reset").disabled(true))
}

fn button_looks() -> Div {
    let looks = [
        ("Rest", Look::default()),
        (
            "Hover",
            Look {
                hovered: true,
                ..Look::default()
            },
        ),
        (
            "Pressed",
            Look {
                pressed: true,
                ..Look::default()
            },
        ),
        (
            "Focus",
            Look {
                focused: true,
                ..Look::default()
            },
        ),
    ];
    let primary = looks.map(|(name, look)| {
        Button::new(SharedString::from(format!("p-{name}")), name)
            .primary()
            .look(look)
    });
    let normal = looks.map(|(name, look)| Button::new(SharedString::from(format!("n-{name}")), name).look(look));
    line().gap(px(16.)).children(primary).children(normal)
}

fn chips(cx: &App) -> Div {
    line()
        .gap(px(12.))
        .child(Chip::in_spec())
        .child(Chip::local_only())
        .child(Chip::new("string"))
        .child(Chip::new("integer, int32"))
        .child(Chip::new("orders").on_remove("remove-orders", |_, _, _| ()))
        .child(required_mark(cx))
        .children(["GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"].map(MethodLabel::new))
        .child(StatusLabel::new(201).reason("Created"))
        .child(StatusLabel::new(304))
        .child(StatusLabel::new(404).reason("Not Found"))
        .child(StatusLabel::new("5XX"))
}

fn text_samples(cx: &App) -> Div {
    let muted = cx.colors().muted;
    column()
        .child(display("API Kitten 3.1"))
        .child(heading("Heading 22: No endpoint open"))
        .child(
            line()
                .child(subheading("Subheading with 42 digits"))
                .child(label("Label 14").color(muted)),
        )
        .child(
            line()
                .child(code("code /orders/{orderId} => 0O 1lI"))
                .child(code("bold code 201 Created").bold())
                .child(note("note 12px").color(muted))
                .child(note("bold note").bold()),
        )
        .child(
            div()
                .w(px(220.))
                .child(code("truncated /a/very/long/path/that/does/not/fit").truncate()),
        )
}

fn icons() -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap(px(14.))
        .children(Icon::ALL.iter().map(|glyph| icon(*glyph)))
}

impl Render for Controls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .child(section("Buttons", cx).child(buttons()).child(button_looks()))
            .child(section("Toggles", cx).child(self.toggles(cx)))
            .child(section("Choices", cx).child(self.choices(cx)).child(self.tabs(cx)))
            .child(section("Fields", cx).child(self.fields()))
            .child(section("Chips and labels", cx).child(chips(cx)))
            .child(section("Icons", cx).child(icons()))
            .child(section("Text", cx).child(text_samples(cx)))
    }
}
