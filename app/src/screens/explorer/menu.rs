use gpui_kit::{Context, WeakEntity, Window};
use kitten_ui::{
    icon::Icon,
    menu::{Menu, MenuItem},
};

use super::ExplorerPanel;
use crate::commands::NewEndpoint;
use crate::state::View;

impl ExplorerPanel {
    pub(super) fn menu(&self, panel: WeakEntity<Self>) -> Menu {
        let new_endpoint = MenuItem::new("New endpoint")
            .icon(Icon::Plus)
            .on_select(|_, window, cx| window.dispatch_action(Box::new(NewEndpoint), cx));
        let operation = self.operation_under_cursor().and_then(|key| {
            let outline = &self.snapshot.as_ref()?.outline;
            let pointer = outline.operation(&key)?.pointer.clone();
            Some((key, pointer))
        });
        let Some((key, pointer)) = operation else {
            return Menu::new().item(new_endpoint);
        };
        let (open, edit, duplicate, delete) = (key.clone(), key.clone(), key.clone(), key);
        Menu::new()
            .item(item(&panel, "Open", Icon::Send, move |panel, _, cx| {
                panel.open_in(View::Send, open.clone(), cx)
            }))
            .item(item(&panel, "Edit", Icon::Pencil, move |panel, _, cx| {
                panel.open_in(View::Endpoints, edit.clone(), cx)
            }))
            .item(item(&panel, "Show in source", Icon::Code, move |panel, _, cx| {
                panel.show_in_source(pointer.clone(), cx)
            }))
            .item(item(&panel, "Duplicate", Icon::Copy, move |panel, _, cx| {
                panel.duplicate(duplicate.clone(), cx)
            }))
            .separator()
            .item(
                item(&panel, "Delete", Icon::Trash, move |panel, _, cx| {
                    panel.ask_to_delete(delete.clone(), cx)
                })
                .danger(),
            )
    }
}

fn item(
    panel: &WeakEntity<ExplorerPanel>,
    title: &'static str,
    icon: Icon,
    run: impl Fn(&mut ExplorerPanel, &mut Window, &mut Context<ExplorerPanel>) + 'static,
) -> MenuItem {
    let panel = panel.clone();
    MenuItem::new(title).icon(icon).on_select(move |_, window, cx| {
        let _ = panel.update(cx, |panel, cx| run(panel, window, cx));
    })
}
