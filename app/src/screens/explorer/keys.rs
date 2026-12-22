use gpui_kit::{Context, KeyDownEvent, Window};

use super::{ExplorerPanel, tree::Item};
use crate::state::OperationKey;

const PAGE: usize = 10;

impl ExplorerPanel {
    pub(super) fn on_list_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() || self.items.is_empty() {
            return;
        }
        let last = self.items.len() - 1;
        let at = self.cursor_position();
        match event.keystroke.key.as_str() {
            "down" => self.move_cursor(at.map_or(0, |at| (at + 1).min(last)), cx),
            "up" => self.move_cursor(at.map_or(0, |at| at.saturating_sub(1)), cx),
            "pagedown" => self.move_cursor(at.map_or(0, |at| (at + PAGE).min(last)), cx),
            "pageup" => self.move_cursor(at.map_or(0, |at| at.saturating_sub(PAGE)), cx),
            "home" => self.move_cursor(0, cx),
            "end" => self.move_cursor(last, cx),
            "left" => self.fold_or_go_up(at, cx),
            "right" => self.unfold_or_go_down(at, cx),
            "enter" | "space" => {
                if let Some(at) = at {
                    self.activate(at, cx);
                }
            }
            "delete" => {
                if let Some(key) = self.operation_under_cursor() {
                    self.ask_to_delete(key, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    fn fold_or_go_up(&mut self, at: Option<usize>, cx: &mut Context<Self>) {
        let Some(at) = at else { return };
        match self.items.get(at) {
            Some(Item::Header { open: true, .. }) => self.toggle(at, cx),
            Some(item) => {
                if let Some(header) = item.header() {
                    self.move_cursor(header, cx);
                }
            }
            None => {}
        }
    }

    fn unfold_or_go_down(&mut self, at: Option<usize>, cx: &mut Context<Self>) {
        let Some(at) = at else { return };
        match self.items.get(at) {
            Some(Item::Header { open: false, .. }) => self.toggle(at, cx),
            Some(Item::Header { .. }) => self.move_cursor(at + 1, cx),
            _ => {}
        }
    }

    pub(super) fn operation_under_cursor(&self) -> Option<OperationKey> {
        match self.items.get(self.cursor_position()?)? {
            Item::Operation { index, .. } => {
                let operations = &self.snapshot.as_ref()?.outline.operations;
                operations.get(*index).map(OperationKey::of)
            }
            _ => None,
        }
    }
}
