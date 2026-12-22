use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Render, Role, StatefulInteractiveElement,
    Styled, Window, base::v_virtual_list, component::scroll::ScrollableElement, div, prelude::FluentBuilder, px,
};
use kitten_ui::prelude::*;

use super::ExplorerPanel;
use crate::commands::NewEndpoint;

impl Render for ExplorerPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_document = self.document.is_some();
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .when(has_document, |panel| panel.child(self.toolbar(cx)))
            .child(self.body(cx))
            .children(self.delete_dialog(cx))
    }
}

impl ExplorerPanel {
    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let field = TextField::new(&self.filter)
            .accessible_label("Filter endpoints")
            .icon(Icon::Search);
        let new_endpoint = IconButton::new("new-endpoint", Icon::Plus, "New endpoint")
            .on_click(|_, window, cx| window.dispatch_action(Box::new(NewEndpoint), cx));
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .pl(px(12.))
            .pr(px(10.))
            .py(px(8.))
            .on_key_down(cx.listener(|panel, event: &gpui_kit::KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "escape" if !panel.filter_text(cx).is_empty() => panel.clear_filter(window, cx),
                    "down" => {
                        panel.focus.focus(window, cx);
                        panel.move_cursor(0, cx);
                    }
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(div().flex_1().min_w_0().child(field))
            .child(new_endpoint)
    }

    fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.document.is_none() {
            return self.without_document(cx);
        }
        if self.items.is_empty() {
            return self.without_items(cx);
        }
        let panel = cx.entity().downgrade();
        let menu = ContextMenu::new("endpoint-menu", move |_, cx| {
            let builder = panel.upgrade().map(|entity| entity.read(cx).menu(panel.clone()));
            builder.unwrap_or_default()
        });
        let list = v_virtual_list(cx.entity(), "endpoints", self.sizes.clone(), Self::rows)
            .track_scroll(&self.scroll)
            .size_full();
        let menu = menu.child(
            div()
                .id("endpoint-tree")
                .role(Role::Tree)
                .aria_label("Endpoints")
                .relative()
                .size_full()
                .track_focus(&self.focus.clone().tab_index(0).tab_stop(true))
                .on_key_down(cx.listener(Self::on_list_key))
                .child(list)
                .vertical_scrollbar(&self.scroll),
        );
        filled(menu).into_any_element()
    }

    fn without_document(&self, cx: &mut Context<Self>) -> AnyElement {
        let message = if self.state.workspace.read(cx).is_opening() {
            "Opening the spec…"
        } else {
            "Open an OpenAPI file to see its endpoints."
        };
        self.message(message, None, cx)
    }

    fn without_items(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.filter_text(cx).trim().is_empty() {
            let add = Button::new("first-endpoint", "New endpoint")
                .icon(Icon::Plus)
                .on_click(|_, window, cx| window.dispatch_action(Box::new(NewEndpoint), cx));
            return self.message("No endpoints yet. Add the first one.", Some(add), cx);
        }
        let clear = Button::new("clear-filter", "Clear filter")
            .on_click(cx.listener(|panel, _, window, cx| panel.clear_filter(window, cx)));
        self.message("No endpoints match the filter.", Some(clear), cx)
    }

    fn message(&self, message: &'static str, action: Option<Button>, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("endpoint-message")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .p(px(16.))
            .track_focus(&self.focus)
            .child(mascot(Mascot::Idle).scale(4))
            .child(
                div()
                    .w_full()
                    .text_center()
                    .child(code(message).wrap().color(cx.colors().muted)),
            )
            .children(action)
            .into_any_element()
    }

    fn delete_dialog(&self, cx: &mut Context<Self>) -> Option<Dialog> {
        let key = self.deleting.as_ref()?;
        let cancel =
            Button::new("keep-endpoint", "Cancel").on_click(cx.listener(|panel, _, _, cx| panel.keep_endpoint(cx)));
        let delete = Button::new("delete-endpoint", "Delete endpoint")
            .danger()
            .on_click(cx.listener(|panel, _, window, cx| panel.delete_endpoint(window, cx)));
        let body = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(16.))
            .child(code(key.to_string()).wrap().bold())
            .child(code("This removes the endpoint from the spec. You can undo it until the spec is closed.").wrap());
        Some(
            Dialog::new("confirm-delete", "Delete this endpoint?")
                .width(440.)
                .on_close(cx.listener(|panel, _, _, cx| panel.keep_endpoint(cx)))
                .child(body)
                .footer(spacer())
                .footer(cancel)
                .footer(delete),
        )
    }
}

fn filled(content: impl IntoElement) -> impl IntoElement {
    div().grid().grid_cols(1).grid_rows(1).flex_1().min_h_0().child(content)
}
