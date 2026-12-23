use std::rc::Rc;

use gpui_kit::{App, Window, base::dock::PanelId};

use crate::menu::Menu;

pub type HidePanel = Rc<dyn Fn(&mut Window, &mut App)>;

type FindHide = Rc<dyn Fn(PanelId, &App) -> Option<HidePanel>>;
type BuildMenu = Rc<dyn Fn(&App) -> Menu>;

#[derive(Clone, Default)]
pub struct TabMenus {
    hide: Option<FindHide>,
    more: Option<BuildMenu>,
}

impl TabMenus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn hide(mut self, find: impl Fn(PanelId, &App) -> Option<HidePanel> + 'static) -> Self {
        self.hide = Some(Rc::new(find));
        self
    }

    pub fn more(mut self, build: impl Fn(&App) -> Menu + 'static) -> Self {
        self.more = Some(Rc::new(build));
        self
    }

    pub(super) fn hide_of(&self, panel: PanelId, cx: &App) -> Option<HidePanel> {
        self.hide.as_ref().and_then(|find| find(panel, cx))
    }

    pub(super) fn more_items(&self, cx: &App) -> Menu {
        let items = self.more.as_ref().map(|build| build(cx)).unwrap_or_default();
        if items.is_empty() {
            items
        } else {
            Menu::new().separator().append(items)
        }
    }
}
