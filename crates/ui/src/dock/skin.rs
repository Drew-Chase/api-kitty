use std::rc::Rc;

use gpui_kit::{
    AnyElement, AnyView, App, Axis, Div, InteractiveElement, IntoElement, ParentElement, Stateful, Styled, WeakEntity,
    Window,
    base::{
        ResizeHandleContext,
        dock::{DockArea, DockAreaRenderer, DropIndicator, TabGroupContext, TabGroupRenderer},
    },
    div,
    prelude::FluentBuilder,
    px,
};

use super::{drop_preview::drop_preview, tab_bar::tab_bar, tab_menu::TabMenus};
use crate::{
    pixel::{PixelBox, STROKE},
    theme::ThemeContext,
};

const GRIP_LENGTH: f32 = 24.;

pub(super) struct DockSkin {
    area: WeakEntity<DockArea>,
    menus: TabMenus,
}

impl DockSkin {
    pub(super) fn shared(area: WeakEntity<DockArea>, menus: TabMenus) -> Rc<dyn DockAreaRenderer> {
        Rc::new(Self { area, menus })
    }
}

impl DockAreaRenderer for DockSkin {
    fn render_split_handle(&self, handle: &ResizeHandleContext, _: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let colors = cx.colors();
        let color = if handle.is_active() {
            colors.accent
        } else {
            colors.border
        };
        let between_columns = handle.axis() == Axis::Horizontal;
        let grip = div().flex_none().bg(color).map(|grip| {
            if between_columns {
                grip.w(STROKE).h(px(GRIP_LENGTH))
            } else {
                grip.w(px(GRIP_LENGTH)).h(STROKE)
            }
        });
        Some(
            div()
                .flex()
                .size_full()
                .items_center()
                .justify_center()
                .child(grip)
                .into_any_element(),
        )
    }

    fn tab_group_renderer(&self) -> Rc<dyn TabGroupRenderer> {
        Rc::new(TabGroupSkin {
            area: self.area.clone(),
            menus: self.menus.clone(),
        })
    }
}

struct TabGroupSkin {
    area: WeakEntity<DockArea>,
    menus: TabMenus,
}

impl TabGroupRenderer for TabGroupSkin {
    fn frame(&self, group: &TabGroupContext, _: &mut Window, cx: &mut App) -> Stateful<Div> {
        div()
            .id(("group", group.node().as_u64()))
            .relative()
            .p(px(6.))
            .child(div().absolute().inset(px(4.)).child(PixelBox::panel(cx)))
    }

    fn content_frame(&self, group: &TabGroupContext, _: &mut Window, _: &mut App) -> Stateful<Div> {
        div().id(("content", group.node().as_u64())).relative()
    }

    fn render_tab_bar(&self, group: &TabGroupContext, window: &mut Window, cx: &mut App) -> AnyElement {
        tab_bar(group, &self.area, &self.menus, window, cx)
    }

    fn render_active_panel(&self, panel: AnyView, _: &TabGroupContext, _: &mut Window, _: &mut App) -> AnyElement {
        div().size_full().child(panel).into_any_element()
    }

    fn render_drop_indicator(&self, drop: DropIndicator, _: &mut Window, cx: &mut App) -> Option<AnyElement> {
        Some(drop_preview(drop.placement(), drop.bounds().size, cx))
    }
}
