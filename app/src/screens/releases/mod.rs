mod view;

pub use view::installing;

use std::sync::Arc;

use gpui_kit::{
    Context, DismissEvent, EventEmitter, KeyDownEvent, ListAlignment, ListOffset, ListState, ScrollStrategy,
    Subscription, UniformListScrollHandle, Window, px,
};
use kitten_update::Releases;

use crate::state::AppState;

const OVERDRAW: f32 = 600.;

pub struct ReleasesDialog {
    state: AppState,
    releases: Arc<Releases>,
    selected: usize,
    notes: ListState,
    versions: UniformListScrollHandle,
    _updates: Subscription,
}

impl EventEmitter<DismissEvent> for ReleasesDialog {}

impl ReleasesDialog {
    pub fn new(state: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let updates = cx.observe(&state.updates, |dialog, _, cx| dialog.follow_updates(cx));
        let notes = ListState::new(0, ListAlignment::Top, px(OVERDRAW));
        let weak = cx.weak_entity();
        notes.set_scroll_handler(move |_, _, cx| {
            let weak = weak.clone();
            cx.defer(move |cx| {
                let _ = weak.update(cx, |dialog, cx| dialog.follow_scrolling(cx));
            });
        });
        let mut dialog = Self {
            state,
            releases: Arc::default(),
            selected: 0,
            notes,
            versions: UniformListScrollHandle::new(),
            _updates: updates,
        };
        dialog.follow_updates(cx);
        dialog.state.updates.update(cx, |updates, cx| updates.check(cx));
        dialog
    }

    fn follow_updates(&mut self, cx: &mut Context<Self>) {
        let updates = self.state.updates.read(cx);
        let releases = Arc::clone(updates.releases());
        if releases != self.releases {
            let chosen = self.releases.all().get(self.selected).map(|release| &release.version);
            let wanted = chosen.unwrap_or(updates.current());
            let selected = releases.position_of(wanted).unwrap_or_default();
            self.notes.reset(releases.all().len());
            self.releases = releases;
            self.select(selected, cx);
        }
        cx.notify();
    }

    pub fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.mark(index, cx);
        self.notes.scroll_to(ListOffset {
            item_ix: index,
            offset_in_item: px(0.),
        });
    }

    fn mark(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = index;
        self.versions.scroll_to_item(index, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn follow_scrolling(&mut self, cx: &mut Context<Self>) {
        let last = self.releases.all().len().saturating_sub(1);
        let shown = match self.notes.is_scrolled_to_end() {
            Some(true) => last,
            _ => self.notes.logical_scroll_top().item_ix.min(last),
        };
        if shown != self.selected {
            self.mark(shown, cx);
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let last = self.releases.all().len().saturating_sub(1);
        let wanted = match event.keystroke.key.as_str() {
            "up" => self.selected.saturating_sub(1),
            "down" => (self.selected + 1).min(last),
            "home" => 0,
            "end" => last,
            _ => return,
        };
        cx.stop_propagation();
        self.select(wanted, cx);
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/releases/mod.rs"]
mod tests;
