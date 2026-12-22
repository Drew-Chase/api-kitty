use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Render, Role, StatefulInteractiveElement,
    Styled, Window, component::scroll::ScrollableElement, div, prelude::FluentBuilder, px, uniform_list,
};
use kitten_ui::prelude::*;

use super::HistoryPanel;
use crate::commands::SendRequest;

impl Render for HistoryPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_entries = self.entry_count(cx) > 0;
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .on_key_down(cx.listener(Self::on_panel_key))
            .when(has_entries && self.is_filtering, |panel| {
                panel.child(self.filter_bar(cx))
            })
            .when(has_entries, |panel| panel.child(self.header(cx)))
            .child(self.body(cx))
            .children(self.clear_dialog(cx))
    }
}

impl HistoryPanel {
    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let filter = IconButton::new("show-filter", Icon::Search, "Filter history")
            .selected(self.is_filtering)
            .on_click(cx.listener(|panel, _, window, cx| match panel.is_filtering {
                true => panel.hide_filter(window, cx),
                false => panel.show_filter(window, cx),
            }));
        let clear = IconButton::new("clear-history", Icon::Trash, "Clear history")
            .on_click(cx.listener(|panel, _, _, cx| panel.ask_to_clear(cx)));
        div()
            .relative()
            .flex_none()
            .w_full()
            .child(TableHeader::new(self.columns.clone()))
            .child(
                div()
                    .absolute()
                    .right(px(8.))
                    .top_0()
                    .bottom(px(2.))
                    .flex()
                    .items_center()
                    .child(filter)
                    .child(clear),
            )
    }

    fn filter_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let field = TextField::new(&self.filter)
            .accessible_label("Filter history")
            .icon(Icon::Search);
        div()
            .flex()
            .flex_none()
            .px(px(12.))
            .py(px(6.))
            .line_below(cx)
            .on_key_down(cx.listener(|panel, event: &gpui_kit::KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    panel.hide_filter(window, cx);
                }
            }))
            .child(div().flex_1().max_w(px(360.)).child(field))
    }

    fn body(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.document.is_none() {
            return self.message("Open a spec to see the requests you sent.", cx);
        }
        if self.entry_count(cx) == 0 {
            return self.message("No requests yet. Send one and it shows up here.", cx);
        }
        if self.shown.is_empty() {
            return self.message("No requests match the filter.", cx);
        }
        let list = uniform_list("history-rows", self.shown.len(), cx.processor(Self::rows))
            .track_scroll(&self.scroll)
            .size_full();
        let panel = cx.entity().downgrade();
        let menu = ContextMenu::new("history-menu", move |_, cx| {
            let Some(entity) = panel.upgrade() else {
                return Menu::new();
            };
            entity.read(cx).menu(panel.clone())
        });
        let menu = menu.child(
            div()
                .id("history-list")
                .role(Role::Table)
                .aria_label("Sent requests")
                .relative()
                .size_full()
                .track_focus(&self.focus.clone().tab_index(0).tab_stop(true))
                .on_key_down(cx.listener(Self::on_list_key))
                .on_action(cx.listener(|panel, _: &SendRequest, _, cx| {
                    if let Some(id) = panel.cursor {
                        panel.send_again(id, cx);
                    }
                }))
                .child(list)
                .vertical_scrollbar(&self.scroll),
        );
        filled(menu).into_any_element()
    }

    fn menu(&self, panel: gpui_kit::WeakEntity<Self>) -> Menu {
        let Some(id) = self.cursor else { return Menu::new() };
        let (send, open, clear) = (panel.clone(), panel.clone(), panel);
        Menu::new()
            .item(MenuItem::new("Send again").icon(Icon::Send).on_select(move |_, _, cx| {
                let _ = send.update(cx, |panel, cx| panel.send_again(id, cx));
            }))
            .item(
                MenuItem::new("Open endpoint")
                    .icon(Icon::Folder)
                    .on_select(move |_, _, cx| {
                        let _ = open.update(cx, |panel, cx| panel.open_entry(id, cx));
                    }),
            )
            .separator()
            .item(
                MenuItem::new("Clear history")
                    .icon(Icon::Trash)
                    .danger()
                    .on_select(move |_, _, cx| {
                        let _ = clear.update(cx, |panel, cx| panel.ask_to_clear(cx));
                    }),
            )
    }

    fn message(&self, message: &'static str, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("history-message")
            .flex()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .gap(px(16.))
            .p(px(16.))
            .track_focus(&self.focus)
            .child(mascot(Mascot::Idle).scale(3))
            .child(code(message).wrap().color(cx.colors().muted))
            .into_any_element()
    }

    fn clear_dialog(&self, cx: &mut Context<Self>) -> Option<Dialog> {
        if !self.confirming_clear {
            return None;
        }
        let cancel =
            Button::new("keep-history", "Cancel").on_click(cx.listener(|panel, _, _, cx| panel.keep_history(cx)));
        let clear = Button::new("confirm-clear", "Clear history")
            .danger()
            .on_click(cx.listener(|panel, _, window, cx| panel.clear_history(window, cx)));
        let body = div()
            .p(px(16.))
            .child(code("This deletes every sent request of this spec from this computer. It can't be undone.").wrap());
        Some(
            Dialog::new("confirm-clear-history", "Clear history?")
                .width(440.)
                .on_close(cx.listener(|panel, _, _, cx| panel.keep_history(cx)))
                .child(body)
                .footer(spacer())
                .footer(cancel)
                .footer(clear),
        )
    }
}

fn filled(content: impl IntoElement) -> impl IntoElement {
    div().grid().grid_cols(1).grid_rows(1).flex_1().min_h_0().child(content)
}
