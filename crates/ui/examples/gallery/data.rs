use std::rc::Rc;

use gpui_kit::{
    Context, Entity, IntoElement, ParentElement, Render, Styled, Window, component::input::InputState, div, px,
};
use kitten_ui::{pixel::unsaved_marker, prelude::*, text_field::text_state};

const ENDPOINTS: [(&str, &str); 5] = [
    ("GET", "/orders"),
    ("POST", "/orders"),
    ("GET", "/orders/{orderId}"),
    ("PATCH", "/orders/{orderId}"),
    ("DELETE", "/orders/{orderId}/with/a/very/long/path"),
];

pub struct Data {
    open: bool,
    endpoint: usize,
    response: usize,
    send_limit: bool,
    limit: Entity<InputState>,
    header_name: Entity<InputState>,
    header_value: Entity<InputState>,
}

impl Data {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            open: true,
            endpoint: 1,
            response: 0,
            send_limit: true,
            limit: text_state("20", "Not set", window, cx),
            header_name: text_state("X-Request-Id", "Name", window, cx),
            header_value: text_state("purr-1", "Value", window, cx),
        }
    }

    fn tree(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let endpoints = ENDPOINTS
            .iter()
            .enumerate()
            .filter(|_| self.open)
            .map(|(index, (method, path))| {
                let row = Row::tree(("endpoint", index), 1)
                    .accessible_label(format!("{method} {path}"))
                    .selected(index == self.endpoint)
                    .child(MethodLabel::new(method).in_column())
                    .child(code(*path).truncate())
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.endpoint = index;
                        cx.notify();
                    }));
                let row = if index == 1 {
                    row.trailing(unsaved_marker(cx))
                } else {
                    row
                };
                ContextMenu::new(("endpoint-menu", index), |_, _| endpoint_menu()).child(row)
            });
        card(cx)
            .w(px(280.))
            .flex_none()
            .child(
                BranchRow::new("orders", "Orders", self.open)
                    .count(ENDPOINTS.len())
                    .on_toggle(cx.listener(|view, _, _, cx| {
                        view.open = !view.open;
                        cx.notify();
                    })),
            )
            .children(endpoints.collect::<Vec<_>>())
            .child(BranchRow::new("cats", "Cats", false).count(3).on_toggle(|_, _, _| ()))
    }

    fn responses(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let columns: Rc<[Column]> = [
            Column::fixed("Status", 90.),
            Column::share("Description", 2.),
            Column::share("Schema", 1.),
        ]
        .into();
        let rows = [
            (200, "A page of orders", "OrderList"),
            (400, "A bad filter", "Error"),
            (500, "Kitchen fire", "Error"),
        ];
        let rows = rows
            .into_iter()
            .enumerate()
            .map(|(index, (status, description, schema))| {
                TableRow::new(("response", index), columns.clone())
                    .cell(StatusLabel::new(status))
                    .cell(code(description).truncate())
                    .cell(code(schema).truncate().color(cx.colors().primary))
                    .selected(index == self.response)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.response = index;
                        cx.notify();
                    }))
            });
        card(cx)
            .child(TableHeader::new(columns.clone()))
            .children(rows.collect::<Vec<_>>())
    }

    fn parameters(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        card(cx)
            .child(KeyValueHeader)
            .child(
                KeyValueRow::new(
                    "limit",
                    "limit",
                    TextField::new(&self.limit).bare().accessible_label("limit"),
                )
                .kind("integer, int32")
                .required(true)
                .note("How many orders to return, 100 at most")
                .enabled(self.send_limit)
                .on_enable(cx.listener(|view, on: &bool, _, cx| {
                    view.send_limit = *on;
                    cx.notify();
                })),
            )
            .child(
                KeyValueRow::editable(
                    "header",
                    TextField::new(&self.header_name).bare(),
                    TextField::new(&self.header_value).bare(),
                )
                .note("Not in the spec")
                .on_enable(|_, _, _| ())
                .on_remove(|_, _, _| ()),
            )
    }
}

fn endpoint_menu() -> Menu {
    Menu::new()
        .item(MenuItem::new("Open").icon(Icon::Send).on_select(|_, _, _| ()))
        .item(MenuItem::new("Copy as curl").icon(Icon::Copy).on_select(|_, _, _| ()))
        .separator()
        .item(
            MenuItem::new("Delete")
                .icon(Icon::Trash)
                .danger()
                .on_select(|_, _, _| ()),
        )
}

impl Render for Data {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .gap(px(16.))
            .p(px(16.))
            .items_start()
            .child(self.tree(cx))
            .child(
                column()
                    .flex_1()
                    .gap(px(16.))
                    .child(self.responses(cx))
                    .child(self.parameters(cx))
                    .child(Notice::new(
                        Icon::Warn,
                        "The response does not match the schema of status 200",
                    ))
                    .child(
                        Notice::local_only("Values you enter here stay on this computer")
                            .trailing(Button::new("more", "More")),
                    ),
            )
    }
}
