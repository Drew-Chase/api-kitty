mod drop_preview;
mod edge;
mod face;
mod skin;
mod stage;
mod tab_bar;
mod tab_menu;

use gpui_kit::{App, AppContext, Entity, SharedString, Window, base::dock::DockArea};

pub use self::{
    edge::{WindowEdge, dock_to_edge},
    face::{PanelFace, PanelMark, register_face},
    stage::DockStage,
    tab_menu::{HidePanel, TabMenus},
};

pub(crate) fn init(cx: &mut App) {
    face::init(cx);
}

pub fn dock_area(
    id: impl Into<SharedString>,
    version: Option<usize>,
    menus: TabMenus,
    window: &mut Window,
    cx: &mut App,
) -> Entity<DockArea> {
    cx.new(|cx| {
        let area = cx.weak_entity();
        DockArea::new(id, version, window, cx).with_renderer(skin::DockSkin::shared(area, menus))
    })
}
