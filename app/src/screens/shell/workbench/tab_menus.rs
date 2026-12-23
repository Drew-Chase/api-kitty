use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::{Action, Context, SharedString, WeakEntity, Window, base::dock::PanelId};
use kitten_ui::{
    dock::{HidePanel, TabMenus},
    prelude::*,
    toast::{self, Toast},
};

use super::arrangement::Slot;
use super::{PanelKind, Workbench};
use crate::commands::{self, ToggleDocs, ToggleEndpoints, ToggleHistory, ToggleProblems, ToggleResponse};

pub(super) fn shortcuts() -> HashMap<PanelKind, SharedString> {
    let toggles: [(PanelKind, Box<dyn Action>); 5] = [
        (PanelKind::Explorer, Box::new(ToggleEndpoints)),
        (PanelKind::Response, Box::new(ToggleResponse)),
        (PanelKind::Docs, Box::new(ToggleDocs)),
        (PanelKind::History, Box::new(ToggleHistory)),
        (PanelKind::Problems, Box::new(ToggleProblems)),
    ];
    let written = toggles.into_iter().filter_map(|(kind, action)| {
        let keys = commands::shortcut_text(action.as_ref())?;
        Some((kind, keys.into()))
    });
    written.collect()
}

fn later(
    workbench: &WeakEntity<Workbench>,
    change: impl Fn(&mut Workbench, &mut Window, &mut Context<Workbench>) + 'static,
) -> HidePanel {
    let workbench = workbench.clone();
    let change = Rc::new(change);
    Rc::new(move |window, cx| {
        let (workbench, change) = (workbench.clone(), change.clone());
        window.defer(cx, move |window, cx| {
            let _ = workbench.update(cx, |workbench, cx| change(workbench, window, cx));
        });
    })
}

impl Workbench {
    pub(super) fn tab_menus(&self, cx: &mut Context<Self>) -> TabMenus {
        let (hiding, listing) = (cx.weak_entity(), cx.weak_entity());
        TabMenus::new()
            .hide(move |panel, cx| {
                let kind = hiding.upgrade()?.read(cx).hideable(panel)?;
                Some(later(&hiding, move |workbench, window, cx| {
                    workbench.hide_from_tab(kind, window, cx);
                }))
            })
            .more(move |cx| {
                let workbench = listing.upgrade();
                let menu = workbench.map(|workbench| workbench.read(cx).panels_menu(&listing));
                menu.unwrap_or_default()
            })
    }

    fn hideable(&self, panel: PanelId) -> Option<PanelKind> {
        match self.slot_of(panel)? {
            Slot::Panel(kind) if kind.can_hide() => Some(kind),
            _ => None,
        }
    }

    pub fn hide_from_tab(&mut self, kind: PanelKind, window: &mut Window, cx: &mut Context<Self>) {
        self.hide(kind, window, cx);
        if !std::mem::replace(&mut self.has_explained_hiding, true) {
            let title = kind.title();
            let message = format!("{title} is hidden. To show it again, right-click any tab or open the View menu.");
            toast::show(Toast::info(message), cx);
        }
    }

    pub fn panel_items(&self, workbench: &WeakEntity<Self>) -> Vec<MenuItem> {
        let items = self.offered_panels().into_iter().map(|kind| {
            let is_open = self.is_open(kind);
            let toggle = later(workbench, move |workbench, window, cx| {
                workbench.set_open(kind, !is_open, window, cx);
            });
            let item = MenuItem::new(kind.title())
                .checked(is_open)
                .on_select(move |_, window, cx| toggle(window, cx));
            match self.shortcuts.get(&kind) {
                Some(keys) => item.shortcut(keys.clone()),
                None => item,
            }
        });
        items.collect()
    }

    fn panels_menu(&self, workbench: &WeakEntity<Self>) -> Menu {
        let reset = later(workbench, |workbench, window, cx| workbench.reset_layout(window, cx));
        Menu::new()
            .heading("Panels")
            .items(self.panel_items(workbench))
            .separator()
            .item(MenuItem::new("Reset panel layout").on_select(move |_, window, cx| reset(window, cx)))
    }
}

#[cfg(test)]
#[path = "../../../../tests/screens/shell/workbench/tab_menus.rs"]
mod tests;
