use gpui_kit::InteractiveElement;
use gpui_kit::{
    ClickEvent, Context, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px,
};
use kitten_spec::Operation;
use kitten_ui::{method::method_color, pixel::PixelStyled, prelude::*};

use super::RequestPanel;
use super::summary::MissingPathValues;
use crate::commands::{CancelRequest, SendRequest};
use crate::request::RequestDraft;
use crate::state::OperationKey;

const SERVER_PLACEHOLDER: &str = "{{server}}";

impl RequestPanel {
    pub(super) fn address_bar(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let address = TextField::new(&self.address)
            .prefix(SERVER_PLACEHOLDER)
            .read_only(true)
            .accessible_label("Request address");
        toolbar()
            .px(px(10.))
            .child(self.method_menu(cx))
            .child(
                div()
                    .id("address")
                    .flex_1()
                    .min_w_0()
                    .tooltip(tooltip(self.full_address(cx)))
                    .child(address),
            )
            .child(self.send_button(cx))
    }

    fn full_address(&self, cx: &Context<Self>) -> SharedString {
        let path = self.address.read(cx).value();
        match self.document.read(cx).active_server() {
            Some(server) => format!("{}{path}", server.secret_scope()).into(),
            None => "This spec has no server yet. Add one, or enter a custom address.".into(),
        }
    }

    fn method_menu(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let current = self.key(cx).clone();
        let operations = self.document.read(cx).outline().operations.iter();
        let mut methods: Vec<_> = operations
            .filter(|operation| operation.path == current.path)
            .map(|operation| operation.method)
            .collect();
        if !methods.contains(&current.method) {
            methods.insert(0, current.method);
        }
        let selected = methods.iter().position(|method| *method == current.method);
        let options = methods.iter().map(|method| {
            let name = method.to_string();
            let color = method_color(&name, cx.colors());
            SelectOption::new(name).color(color)
        });
        Select::new("method", "Method on this path", selected)
            .options(options.collect::<Vec<_>>())
            .on_select(cx.listener(move |panel, index: &usize, _, cx| {
                if let Some(method) = methods.get(*index) {
                    let key = OperationKey::new(*method, current.path.clone());
                    panel
                        .document
                        .update(cx, |document, cx| document.open_operation(key, cx));
                }
            }))
    }

    fn send_button(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        if self.session.read(cx).is_sending() {
            return Button::new("cancel", "Cancel")
                .icon(Icon::Close)
                .tooltip("Shift+Esc")
                .on_click(
                    cx.listener(|panel, _: &ClickEvent, window, cx| panel.on_cancel(&CancelRequest, window, cx)),
                );
        }
        Button::new("send", "Send")
            .primary()
            .icon(Icon::Send)
            .tooltip(if cfg!(target_os = "macos") {
                "Cmd+Enter"
            } else {
                "Ctrl+Enter"
            })
            .disabled(self.operation(cx).is_none())
            .on_click(cx.listener(|panel, _: &ClickEvent, window, cx| panel.on_send(&SendRequest, window, cx)))
    }

    pub(super) fn missing_values(
        &self,
        operation: &Operation,
        draft: &RequestDraft,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let missing = MissingPathValues::of(operation, draft);
        if missing.is_empty() {
            return None;
        }
        let strip = line()
            .flex_none()
            .px(px(10.))
            .py(px(6.))
            .line_above(cx)
            .child(icon(Icon::Warn).color(cx.colors().client))
            .child(div().flex_1().min_w_0().child(note(missing.message()).wrap()));
        if missing.to_fill.is_empty() {
            return Some(strip);
        }
        let fill_in = cx.listener(move |panel, _: &ClickEvent, window, cx| {
            panel.show_missing_value(&missing, window, cx);
        });
        Some(strip.child(Button::new("fill-in", "Fill in").on_click(fill_in)))
    }
}
