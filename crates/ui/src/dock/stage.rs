use gpui_kit::{
    App, Context, DragMoveEvent, Entity, InteractiveElement, IntoElement, ParentElement, Render, Styled, Subscription,
    Window,
    base::dock::{DockArea, DragPanel},
    div,
    prelude::FluentBuilder,
    px, relative,
};

use super::{
    drop_preview::{landing_label, landing_mark},
    edge::{EDGE_DEPTH, EDGE_SHARE, WindowEdge, dock_to_edge},
};

const MARGIN: f32 = 6.;

pub struct DockStage {
    area: Entity<DockArea>,
    hovered_edge: Option<WindowEdge>,
    _cancel_on_escape: Subscription,
}

impl DockStage {
    pub fn new(area: Entity<DockArea>, cx: &mut Context<Self>) -> Self {
        let cancel_on_escape = cx.intercept_keystrokes(|event, window, cx| {
            if event.keystroke.key == "escape" && cx.stop_active_drag(window) {
                cx.stop_propagation();
            }
        });
        Self {
            area,
            hovered_edge: None,
            _cancel_on_escape: cancel_on_escape,
        }
    }

    pub fn area(&self) -> &Entity<DockArea> {
        &self.area
    }

    pub fn set_area(&mut self, area: Entity<DockArea>, cx: &mut Context<Self>) {
        self.area = area;
        cx.notify();
    }

    fn on_drag_move(&mut self, drag: &DragMoveEvent<DragPanel>, _: &mut Window, cx: &mut Context<Self>) {
        let edge = WindowEdge::at(drag.event.position, drag.bounds);
        if self.hovered_edge != edge {
            self.hovered_edge = edge;
            cx.notify();
        }
    }

    fn drop_strip(&self, edge: WindowEdge) -> impl IntoElement + use<> {
        let area = self.area.clone();
        let strip = div().id(edge.label()).absolute();
        match edge {
            WindowEdge::Left => strip.left_0().top_0().bottom_0().w(EDGE_DEPTH),
            WindowEdge::Right => strip.right_0().top_0().bottom_0().w(EDGE_DEPTH),
            WindowEdge::Bottom => strip.left_0().right_0().bottom_0().h(EDGE_DEPTH),
        }
        .on_drop(move |drag: &DragPanel, window, cx| {
            cx.stop_propagation();
            dock_to_edge(&area, drag.panel(), edge, window, cx);
        })
    }
}

fn edge_preview(edge: WindowEdge, cx: &App) -> impl IntoElement + use<> {
    let (margin, mark) = (px(MARGIN), landing_mark(cx));
    match edge {
        WindowEdge::Left => mark.left(margin).top(margin).bottom(margin).w(relative(EDGE_SHARE)),
        WindowEdge::Right => mark.right(margin).top(margin).bottom(margin).w(relative(EDGE_SHARE)),
        WindowEdge::Bottom => mark.left(margin).right(margin).bottom(margin).h(relative(EDGE_SHARE)),
    }
    .child(landing_label(edge.label(), cx))
}

impl Render for DockStage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .min_w_0()
            .min_h_0()
            .p(px(MARGIN))
            .on_drag_move::<DragPanel>(cx.listener(Self::on_drag_move))
            .child(self.area.clone())
            .when(cx.has_active_drag(), |stage| {
                stage
                    .children(WindowEdge::ALL.map(|edge| self.drop_strip(edge)))
                    .children(self.hovered_edge.map(|edge| edge_preview(edge, cx)))
            })
    }
}
