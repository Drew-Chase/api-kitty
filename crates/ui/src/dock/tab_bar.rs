use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, AppContext, ClickEvent, Context, Div, InteractiveElement, IntoElement, MouseButton, ParentElement,
    Pixels, Render, Role, ScrollHandle, Stateful, StatefulInteractiveElement, Styled, TestSupportExt, WeakEntity,
    Window,
    base::{
        Placement,
        dock::{DockArea, DragPanel, InsertTarget, PanelId, TabGroupContext},
    },
    div,
    prelude::FluentBuilder,
    px, size,
};

use super::{
    edge::{WindowEdge, dock_to_edge},
    face::{Face, face_of, may_close},
    tab_menu::{HidePanel, TabMenus},
};
use crate::{
    button::IconButton,
    control::{ChoiceGroup, Interactive},
    icon::Icon,
    menu::{ContextMenu, Menu, MenuButton, MenuItem},
    pixel::{FocusRing, PixelBox, PixelStyled, unsaved_marker},
    text::subheading,
    theme::ThemeContext,
};

pub(super) const TAB_BAR_HEIGHT: Pixels = px(34.);

struct TabScroll {
    handle: ScrollHandle,
    shown: Option<PanelId>,
}

pub(super) fn tab_bar(
    group: &TabGroupContext,
    area: &WeakEntity<DockArea>,
    menus: &TabMenus,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let group = Rc::new(group.clone());
    let selecting = group.clone();
    let choices = ChoiceGroup::new(
        &"tab".into(),
        group.panels().len(),
        Some(group.active_ix()),
        Some(Rc::new(move |index, window, cx| {
            selecting.select_tab(*index, window, cx)
        })),
        window,
        cx,
    );
    let scroll = scroll_to_active_tab(&group, window, cx);
    let tabs = (0..group.panels().len())
        .map(|index| tab_with_menu(&group, area, menus, &choices, index, window, cx))
        .collect::<Vec<_>>();
    let colors = cx.colors();
    div()
        .id("tab-bar")
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .h(TAB_BAR_HEIGHT)
        .bg(colors.raised)
        .line_below(cx)
        .child(
            div()
                .id("tabs")
                .role(Role::TabList)
                .flex()
                .flex_1()
                .min_w_0()
                .h_full()
                .overflow_x_scroll()
                .track_scroll(&scroll)
                .children(tabs)
                .child(space_after_tabs(&group, cx)),
        )
        .child(div().flex_none().child(panel_menu(&group, area, menus, cx)))
        .into_any_element()
}

fn scroll_to_active_tab(group: &TabGroupContext, window: &mut Window, cx: &mut App) -> ScrollHandle {
    let scroll = window.use_keyed_state("tab-scroll", cx, |_, _| TabScroll {
        handle: ScrollHandle::new(),
        shown: None,
    });
    let active = group.active_panel().map(|panel| panel.panel_id(cx));
    if scroll.read(cx).shown != active {
        let index = group.active_ix();
        scroll.update(cx, |scroll, _| {
            scroll.shown = active;
            scroll.handle.scroll_to_item(index);
        });
    }
    scroll.read(cx).handle.clone()
}

fn tab_with_menu(
    group: &Rc<TabGroupContext>,
    area: &WeakEntity<DockArea>,
    menus: &TabMenus,
    choices: &ChoiceGroup,
    index: usize,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let hide = menus.hide_of(group.panels()[index].panel_id(cx), cx);
    let (group_for_menu, area, menus) = (group.clone(), area.clone(), menus.clone());
    ContextMenu::new(("tab-menu", index), move |_, cx| {
        tab_menu(&group_for_menu, &area, &menus, index, cx)
    })
    .flex_none()
    .h_full()
    .child(tab(group, choices, index, hide, window, cx))
}

fn closes_with_button(group: &TabGroupContext, index: usize, cx: &App) -> bool {
    let panel = &group.panels()[index];
    face_of(panel.as_ref(), cx).has_close_button && group.is_panel_closable(panel.panel_id(cx), cx)
}

fn tab(
    group: &Rc<TabGroupContext>,
    choices: &ChoiceGroup,
    index: usize,
    hide: Option<HidePanel>,
    window: &Window,
    cx: &App,
) -> impl IntoElement + use<> {
    let colors = cx.colors();
    let panel = &group.panels()[index];
    let face = face_of(panel.as_ref(), cx);
    let is_active = choices.is_selected(index);
    let state = choices.state(index);
    let ink = if is_active || state.is_hovered(cx) {
        colors.text
    } else {
        colors.muted
    };
    let closes = closes_with_button(group, index, cx);
    let has_button = closes || hide.is_some();
    let shows_hide = is_active || state.is_hovered(cx);
    let hide_label = format!("Hide {}", face.title);
    let (zooming, closing, hiding) = (group.clone(), group.clone(), hide.clone());
    div()
        .id(choices.id(index))
        .role(Role::Tab)
        .aria_label(face.title.clone())
        .aria_selected(is_active)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
        .h_full()
        .pl(px(12.))
        .pr(px(if has_button { 4. } else { 12. }))
        .line_right(cx)
        .text_color(ink)
        .when(is_active, |tab| {
            tab.bg(colors.panel)
                .child(div().absolute().top_0().left_0().right_0().h(px(4.)).bg(colors.primary))
        })
        .children(face.mark.as_ref().map(|mark| mark.element()))
        .child(subheading(face.title.clone()))
        .children(face.is_dirty.then(|| unsaved_marker(cx)))
        .children(closes.then(|| {
            let closing = group.clone();
            IconButton::new("close", Icon::Close, "Close tab")
                .on_click(move |_, window, cx| close_panel(&closing, index, window, cx))
        }))
        .children(hide.filter(|_| !closes).map(|hide| {
            let button = IconButton::new("hide", Icon::Close, hide_label).on_click(move |_, window, cx| {
                cx.stop_propagation();
                hide(window, cx);
            });
            div().when(!shows_hide, |slot| slot.invisible()).child(button)
        }))
        .children(FocusRing::Inside.when(state.shows_focus(window, cx), cx))
        .track_pointer(state)
        .track_focus(&choices.focus_stop_of(index, cx))
        .on_click(move |event: &ClickEvent, window, cx| {
            if event.click_count() == 2 {
                zooming.toggle_zoom(window, cx);
            } else {
                zooming.select_tab(index, window, cx);
            }
        })
        .on_key_down(choices.key_handler(index))
        .when(closes, |tab| {
            tab.on_mouse_down(MouseButton::Middle, move |_, window, cx| {
                close_panel(&closing, index, window, cx)
            })
        })
        .when_some(hiding.filter(|_| !closes), |tab, hide| {
            tab.on_mouse_down(MouseButton::Middle, move |_, window, cx| hide(window, cx))
        })
        .map(|tab| accept_drop(tab, group, Some(index), cx))
        .map(|tab| start_drag(tab, group, index, face, cx))
        .test_support()
}

fn close_panel(group: &TabGroupContext, index: usize, window: &mut Window, cx: &mut App) {
    let Some(panel) = group.panels().get(index) else { return };
    if may_close(panel.as_ref(), window, cx) {
        group.close(panel.panel_id(cx), window, cx);
    }
}

fn close_other_panels(group: &TabGroupContext, kept: usize, window: &mut Window, cx: &mut App) {
    let others = (0..group.panels().len()).filter(|index| *index != kept && closes_with_button(group, *index, cx));
    let others: Vec<_> = others.map(|index| group.panels()[index].clone()).collect();
    for panel in others {
        if may_close(panel.as_ref(), window, cx) {
            group.close(panel.panel_id(cx), window, cx);
        }
    }
}

fn tab_menu(
    group: &Rc<TabGroupContext>,
    area: &WeakEntity<DockArea>,
    menus: &TabMenus,
    index: usize,
    cx: &App,
) -> Menu {
    let Some(panel) = group.panels().get(index) else {
        return Menu::new();
    };
    let title = face_of(panel.as_ref(), cx).title;
    let menu = match menus.hide_of(panel.panel_id(cx), cx) {
        Some(hide) if !closes_with_button(group, index, cx) => Menu::new().item(hide_item(&title, hide)),
        _ => close_items(group, index, cx),
    };
    let (zoom, is_shown) = (group.clone(), index == group.active_ix());
    let zoom_label = if group.is_zoomed() && is_shown {
        "Restore"
    } else {
        "Zoom"
    };
    let menu = menu.item(
        MenuItem::new(zoom_label)
            .icon(Icon::Zoom)
            .on_select(move |_, window, cx| {
                if !is_shown {
                    zoom.select_tab(index, window, cx);
                }
                if is_shown || !zoom.is_zoomed() {
                    zoom.toggle_zoom(window, cx);
                }
            }),
    );
    let menu = if group.is_draggable() && !group.is_zoomed() {
        menu.append(move_items(group, area, panel.panel_id(cx)))
    } else {
        menu
    };
    menu.append(menus.more_items(cx))
}

fn hide_item(title: &str, hide: HidePanel) -> MenuItem {
    MenuItem::new(format!("Hide {title}"))
        .icon(Icon::Close)
        .on_select(move |_, window, cx| hide(window, cx))
}

fn close_items(group: &Rc<TabGroupContext>, index: usize, cx: &App) -> Menu {
    if !closes_with_button(group, index, cx) {
        return Menu::new();
    }
    let has_others = (0..group.panels().len()).any(|other| other != index && closes_with_button(group, other, cx));
    let (closing, closing_others) = (group.clone(), group.clone());
    Menu::new()
        .item(
            MenuItem::new("Close tab")
                .icon(Icon::Close)
                .on_select(move |_, window, cx| close_panel(&closing, index, window, cx)),
        )
        .item(
            MenuItem::new("Close other tabs")
                .disabled(!has_others)
                .on_select(move |_, window, cx| close_other_panels(&closing_others, index, window, cx)),
        )
        .separator()
}

fn accept_drop(tab: Stateful<Div>, group: &Rc<TabGroupContext>, index: Option<usize>, cx: &App) -> Stateful<Div> {
    if !group.is_droppable() {
        return tab;
    }
    let accent = cx.colors().accent;
    let group = group.clone();
    tab.drag_over::<DragPanel>(move |style, _, _, _| style.border_l_4().border_color(accent))
        .on_drop(move |drag: &DragPanel, window, cx| {
            cx.stop_propagation();
            group.drop_panel(drag.clone(), index, true, window, cx);
        })
}

fn start_drag(tab: Stateful<Div>, group: &TabGroupContext, index: usize, face: Face, cx: &App) -> Stateful<Div> {
    let Some(drag) = group.drag_panel(index, cx).filter(|_| group.is_draggable()) else {
        return tab;
    };
    tab.on_drag(drag, move |drag, offset, _, cx| {
        cx.stop_propagation();
        drag.set_drag_offset(offset);
        drag.set_preview_size(size(px(120.), px(36.)));
        cx.new(|_| DraggedTab(face.clone()))
    })
}

fn space_after_tabs(group: &Rc<TabGroupContext>, cx: &App) -> impl IntoElement {
    accept_drop(div().id("space").flex_1().h_full(), group, None, cx)
}

fn panel_menu(group: &Rc<TabGroupContext>, area: &WeakEntity<DockArea>, menus: &TabMenus, cx: &App) -> MenuButton {
    let zoom = group.clone();
    let zoom_label = if group.is_zoomed() { "Restore" } else { "Zoom" };
    let active = group.active_panel().map(|panel| panel.panel_id(cx));
    let hide = group.active_panel().and_then(|panel| {
        let hide = menus.hide_of(panel.panel_id(cx), cx)?;
        Some(hide_item(&face_of(panel.as_ref(), cx).title, hide))
    });
    let menu = Menu::new().items(hide).item(
        MenuItem::new(zoom_label)
            .icon(Icon::Zoom)
            .on_select(move |_, window, cx| zoom.toggle_zoom(window, cx)),
    );
    let menu = match active.filter(|_| group.is_draggable() && !group.is_zoomed()) {
        Some(panel) => menu.append(move_items(group, area, panel)),
        None => menu,
    };
    MenuButton::icon("panel-menu", Icon::More, "Panel menu").menu(menu.append(menus.more_items(cx)))
}

fn move_items(group: &TabGroupContext, area: &WeakEntity<DockArea>, panel: PanelId) -> Menu {
    let has_neighbors = group.panels().len() > 1;
    let splits = [
        ("Split left", Placement::Left),
        ("Split right", Placement::Right),
        ("Split up", Placement::Top),
        ("Split down", Placement::Bottom),
    ]
    .map(|(label, placement)| {
        let target = InsertTarget::Split {
            node: group.node(),
            placement,
            size: None,
        };
        let area = area.clone();
        MenuItem::new(label)
            .disabled(!has_neighbors)
            .on_select(move |_, window, cx| {
                area.update(cx, |area, cx| area.move_panel(panel, target, window, cx))
                    .ok();
            })
    });
    let edges = WindowEdge::ALL.map(|edge| {
        let area = area.clone();
        MenuItem::new(edge.label()).on_select(move |_, window, cx| {
            if let Some(area) = area.upgrade() {
                dock_to_edge(&area, panel, edge, window, cx);
            }
        })
    });
    Menu::new().separator().items(splits).separator().items(edges)
}

struct DraggedTab(Face);

impl Render for DraggedTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.colors();
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(36.))
            .px(px(14.))
            .text_color(colors.text)
            .pixel_box(PixelBox::new(colors.panel, colors.primary).shadow(colors.shadow))
            .children(self.0.mark.as_ref().map(|mark| mark.element()))
            .child(subheading(self.0.title.clone()))
    }
}
