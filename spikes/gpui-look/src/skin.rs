//! The API Kitten appearance over gpui-base's dock, which paints nothing itself.

use std::rc::Rc;

use gpui_kit::{
    base::{
        Placement, ResizeHandleContext,
        dock::{DockAreaRenderer, DragPanel, DropIndicator, TabGroupContext, TabGroupRenderer},
    },
    prelude::*,
    *,
};

use crate::{
    look::{c, icon, pixel_box, ui},
    panels::{DemoPanel, Kind},
};

pub struct KittenDock;

impl DockAreaRenderer for KittenDock {
    fn render_split_handle(&self, handle: &ResizeHandleContext, _: &mut Window, cx: &mut App) -> Option<AnyElement> {
        // A 24px grip in the middle of the gap, instead of a full line
        let color = c(cx, if handle.is_active() { "accent" } else { "border" });
        let across = handle.axis() == Axis::Horizontal;
        Some(
            div()
                .flex()
                .size_full()
                .items_center()
                .justify_center()
                .child(div().flex_none().bg(color).map(|grip| if across { grip.w(px(2.)).h(px(24.)) } else { grip.w(px(24.)).h(px(2.)) }))
                .into_any_element(),
        )
    }

    fn tab_group_renderer(&self) -> Rc<dyn TabGroupRenderer> {
        Rc::new(KittenTabs)
    }
}

struct KittenTabs;

fn kind_of(group: &TabGroupContext, ix: usize, cx: &App) -> Option<Kind> {
    group.panels()[ix].as_any().downcast_ref::<Entity<DemoPanel>>().map(|panel| panel.read(cx).kind)
}

impl TabGroupRenderer for KittenTabs {
    fn frame(&self, group: &TabGroupContext, _: &mut Window, cx: &mut App) -> Stateful<Div> {
        // The group owns half of the gap on each side; the box is drawn inside it
        div()
            .id(("group", group.node().as_u64()))
            .relative()
            .p(px(6.))
            .child(div().absolute().top(px(4.)).left(px(4.)).right(px(4.)).bottom(px(4.)).child(pixel_box(c(cx, "panel"), c(cx, "border"), None)))
    }

    fn content_frame(&self, group: &TabGroupContext, _: &mut Window, _: &mut App) -> Stateful<Div> {
        div().id(("content", group.node().as_u64())).relative()
    }

    fn render_tab_bar(&self, group: &TabGroupContext, _: &mut Window, cx: &mut App) -> AnyElement {
        let group = Rc::new(group.clone());
        let (border, accent) = (c(cx, "border"), c(cx, "accent"));
        let mut bar = div().id("tabs").relative().flex().flex_none().h(px(34.)).bg(c(cx, "raised")).border_b_2().border_color(border);
        for ix in 0..group.panels().len() {
            let Some(kind) = kind_of(&group, ix, cx) else { continue };
            let active = ix == group.active_ix();
            let ink = c(cx, if active { "text" } else { "muted" });
            let (select, drop) = (group.clone(), group.clone());
            let tab = div()
                .id(SharedString::from(format!("tab-{}", kind.name())))
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .h_full()
                .px(px(12.))
                .border_r_2()
                .border_color(border)
                .when(active, |tab| {
                    tab.bg(c(cx, "panel")).child(div().absolute().top_0().left_0().right_0().h(px(4.)).bg(c(cx, "primary")))
                })
                .child(kind.mark(ink, cx))
                .child(ui(kind.title(), ink, cx))
                .test_support()
                .on_click(move |_, window, cx| select.select_tab(ix, window, cx))
                .when(group.is_droppable(), |tab| {
                    // Insertion marker on the tab's leading edge
                    tab.drag_over::<DragPanel>(move |style, _, _, _| style.border_l_4().border_color(accent)).on_drop(
                        move |drag: &DragPanel, window, cx| {
                            cx.stop_propagation();
                            drop.drop_panel(drag.clone(), Some(ix), true, window, cx)
                        },
                    )
                });
            let tab = match group.drag_panel(ix, cx).filter(|_| group.is_draggable()) {
                Some(drag) => tab.on_drag(drag, move |drag, offset, _, cx| {
                    cx.stop_propagation();
                    drag.set_drag_offset(offset);
                    drag.set_preview_size(size(px(120.), px(36.)));
                    cx.new(|_| Ghost(kind))
                }),
                None => tab,
            };
            bar = bar.child(tab);
        }
        let (zoom, drop) = (group.clone(), group.clone());
        bar.child(div().id("tab-space").flex_1().h_full().when(group.is_droppable(), |space| {
            space.drag_over::<DragPanel>(move |style, _, _, _| style.border_l_4().border_color(accent)).on_drop(move |drag: &DragPanel, window, cx| {
                cx.stop_propagation();
                drop.drop_panel(drag.clone(), None, true, window, cx)
            })
        }))
        .child(
            div()
                .id(SharedString::from(format!("zoom-{}", kind_of(&group, group.active_ix(), cx).map_or("none", Kind::name))))
                .flex()
                .flex_none()
                .items_center()
                .px(px(8.))
                .cursor_pointer()
                .child(icon!("zoom", c(cx, "muted")))
                .test_support()
                .on_click(move |_, window, cx| zoom.toggle_zoom(window, cx)),
        )
        .into_any_element()
    }

    fn render_active_panel(&self, panel: AnyView, _: &TabGroupContext, _: &mut Window, _: &mut App) -> AnyElement {
        div().size_full().child(panel).into_any_element()
    }

    fn render_drop_indicator(&self, drop: DropIndicator, _: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let (to, primary) = (drop.to(), c(cx, "primary"));
        let label = match drop.placement() {
            Some(Placement::Left) => "Split left",
            Some(Placement::Right) => "Split right",
            Some(Placement::Top) => "Split up",
            Some(Placement::Bottom) => "Split down",
            None => "Add as tab",
        };
        let zone = |row: f32, col: f32, placement: Option<Placement>, cx: &App| {
            let on = drop.placement() == placement;
            div()
                .absolute()
                .left(px(col * 38.))
                .top(px(row * 38.))
                .size(px(32.))
                .child(pixel_box(c(cx, if on { "primary" } else { "raised" }), c(cx, "control"), None))
        };
        let bounds = drop.bounds().size;
        Some(
            div()
                .absolute()
                .size_full()
                .top_0()
                .left_0()
                .child(
                    div()
                        .absolute()
                        .left(to.origin().x)
                        .top(to.origin().y)
                        .w(to.size().width)
                        .h(to.size().height)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(pixel_box(primary.opacity(0.28), primary, None))
                        .child(
                            div()
                                .relative()
                                .px(px(14.))
                                .py(px(6.))
                                .when(drop.placement().is_none(), |chip| chip.mt(px(150.)))
                                .child(pixel_box(c(cx, "panel"), primary, None))
                                .child(ui(label, c(cx, "text"), cx)),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .left(bounds.width / 2. - px(54.))
                        .top(bounds.height / 2. - px(54.))
                        .size(px(108.))
                        .child(zone(0., 1., Some(Placement::Top), cx))
                        .child(zone(1., 0., Some(Placement::Left), cx))
                        .child(zone(1., 1., None, cx))
                        .child(zone(1., 2., Some(Placement::Right), cx))
                        .child(zone(2., 1., Some(Placement::Bottom), cx)),
                )
                .into_any_element(),
        )
    }
}

/// The tab that follows the pointer.
struct Ghost(Kind);

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ink = c(cx, "text");
        div()
            .relative()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(36.))
            .px(px(14.))
            .child(div().absolute().top(px(8.)).left(px(6.)).size_full().bg(c(cx, "shadow")))
            .child(pixel_box(c(cx, "panel"), c(cx, "primary"), None))
            .child(self.0.mark(ink, cx))
            .child(ui(self.0.title(), ink, cx))
    }
}
