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
};
use crate::{
    button::IconButton,
    control::{ChoiceGroup, Interactive},
    icon::Icon,
    menu::{Menu, MenuButton, MenuItem},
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
        .map(|index| tab(&group, &choices, index, window, cx))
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
        .child(div().flex_none().child(panel_menu(&group, area)))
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

fn tab(
    group: &Rc<TabGroupContext>,
    choices: &ChoiceGroup,
    index: usize,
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
    let closes = face.has_close_button && group.is_panel_closable(panel.panel_id(cx), cx);
    let (zooming, closing) = (group.clone(), group.clone());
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
        .pr(px(if closes { 4. } else { 12. }))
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

fn panel_menu(group: &Rc<TabGroupContext>, area: &WeakEntity<DockArea>) -> MenuButton {
    let zoom = group.clone();
    let zoom_label = if group.is_zoomed() { "Restore" } else { "Zoom" };
    let menu = Menu::new().item(
        MenuItem::new(zoom_label)
            .icon(Icon::Zoom)
            .on_select(move |_, window, cx| zoom.toggle_zoom(window, cx)),
    );
    let menu = if group.is_draggable() && !group.is_zoomed() {
        menu.append(move_items(group, area))
    } else {
        menu
    };
    MenuButton::icon("panel-menu", Icon::More, "Panel menu").menu(menu)
}

fn move_items(group: &TabGroupContext, area: &WeakEntity<DockArea>) -> Menu {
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
        let (area, panel) = (area.clone(), group.active_panel().cloned());
        MenuItem::new(label)
            .disabled(!has_neighbors)
            .on_select(move |_, window, cx| {
                let Some(panel) = panel.as_ref().map(|panel| panel.panel_id(cx)) else {
                    return;
                };
                area.update(cx, |area, cx| area.move_panel(panel, target, window, cx))
                    .ok();
            })
    });
    let edges = WindowEdge::ALL.map(|edge| {
        let (area, panel) = (area.clone(), group.active_panel().cloned());
        MenuItem::new(edge.label()).on_select(move |_, window, cx| {
            let (Some(area), Some(panel)) = (area.upgrade(), panel.as_ref()) else {
                return;
            };
            dock_to_edge(&area, panel.panel_id(cx), edge, window, cx);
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
