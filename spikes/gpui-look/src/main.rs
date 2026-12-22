//! Throwaway test of the API Kitten design in GPUI. See README.md. Not app code.

mod look;
mod panels;
mod skin;

use std::{collections::HashMap, rc::Rc, sync::Arc};

use gpui_kit::{
    base::{
        Placement,
        dock::{DockArea, DockAreaState, DockLayout, DockPlacement, DragPanel, InsertTarget, PaneRef, PanelView, register_panel},
    },
    prelude::*,
    *,
};

use look::{Look, button, c, code, sized_ui, sprite};
use panels::{DemoPanel, Kind};
use skin::KittenDock;

/// How much of the window a panel docked to its edge takes.
const EDGE_SHARE: f32 = 0.25;
/// How close to the window edge counts as docking to it.
const EDGE: Pixels = px(14.);

struct Panels(HashMap<&'static str, Entity<DemoPanel>>);
impl Global for Panels {}

struct Shell {
    area: Entity<DockArea>,
    saved: Option<String>,
    /// The window edge a dragged tab is over.
    edge: Option<Placement>,
    _escape: Subscription,
}

impl Shell {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let panels = Kind::ALL.map(|kind| (kind.name(), cx.new(|cx| DemoPanel::new(kind, cx))));
        cx.set_global(Panels(HashMap::from(panels)));
        for kind in Kind::ALL {
            // Restoring hands back the live panel, so its contents survive too
            register_panel(cx, kind.name(), move |_, _, cx| -> Arc<dyn PanelView> { Arc::new(cx.global::<Panels>().0[kind.name()].clone()) });
        }
        let area = cx.new(|cx| DockArea::new("workspace", Some(1), window, cx).with_renderer(Rc::new(KittenDock)));
        // Neither GPUI nor the dock cancels a drag on Esc
        let escape = cx.intercept_keystrokes(|event, window, cx| {
            if event.keystroke.key == "escape" && cx.stop_active_drag(window) {
                cx.stop_propagation();
            }
        });
        let shell = Self { area, saved: None, edge: None, _escape: escape };
        shell.reset(window, cx);
        shell
    }

    fn reset(&self, window: &mut Window, cx: &mut Context<Self>) {
        let panels = &cx.global::<Panels>().0;
        let tabs = |kinds: &[Kind]| kinds.iter().fold(DockLayout::tabs(), |tabs, kind| tabs.panel(panels[kind.name()].clone()));
        let layout = DockLayout::h_split().child(tabs(&[Kind::Endpoints]), Some(px(260.))).child(
            DockLayout::v_split()
                .child(
                    DockLayout::h_split().child(tabs(&[Kind::Book, Kind::Cat]), None).child(tabs(&[Kind::Response, Kind::Docs]), Some(px(440.))),
                    None,
                )
                .child(tabs(&[Kind::History]), Some(px(180.))),
            None,
        );
        self.area.update(cx, |area, cx| area.set_center(layout, window, cx));
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let state: DockAreaState = self.area.read(cx).dump(cx);
        self.saved = serde_json::to_string(&state).ok();
        cx.notify();
    }

    fn restore(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.saved.as_ref().and_then(|json| serde_json::from_str::<DockAreaState>(json).ok()) else { return };
        self.area.update(cx, |area, cx| {
            if let Err(error) = area.load(state, window, cx) {
                eprintln!("restore failed: {error}");
            }
        });
    }

    /// Docking to the window edge is ours: base only splits inside a group.
    fn edge(&self, side: Placement) -> impl IntoElement {
        let area = self.area.clone();
        let strip = div().id(match side {
            Placement::Left => "edge-left",
            Placement::Right => "edge-right",
            _ => "edge-bottom",
        });
        match side {
            Placement::Left => strip.left_0().top_0().bottom_0().w(EDGE),
            Placement::Right => strip.right_0().top_0().bottom_0().w(EDGE),
            _ => strip.left_0().right_0().bottom_0().h(EDGE),
        }
        .absolute()
        .on_drop(move |drag: &DragPanel, window, cx| {
            cx.stop_propagation();
            area.update(cx, |area, cx| {
                let Some(node) = area.layout(DockPlacement::Center).map(|tree| tree.root().id()) else { return };
                let bounds = area.bounds().size;
                let along = if side == Placement::Bottom { bounds.height } else { bounds.width };
                let target = InsertTarget::Split { node, placement: side, size: Some(along * EDGE_SHARE) };
                area.move_panel(drag.panel(), target, window, cx);
                // The dock rescales a named size along with its neighbors, so set the shares outright
                let Some(root) = area.layout(DockPlacement::Center).map(|tree| tree.root()) else { return };
                let PaneRef::Split { sizes, .. } = root.kind() else { return };
                let (node, new) = (root.id(), if side == Placement::Left { 0 } else { sizes.len() - 1 });
                let others = || sizes.iter().enumerate().filter(|(ix, _)| *ix != new);
                let known: Pixels = others().filter_map(|(_, size)| *size).fold(px(0.), |sum, size| sum + size);
                let unknown = others().filter(|(_, size)| size.is_none()).count().max(1) as f32;
                let spare = (along - known).max(px(0.)) / unknown;
                let total = others().fold(px(0.), |sum, (_, size)| sum + size.unwrap_or(spare));
                let sizes = sizes
                    .iter()
                    .enumerate()
                    .map(|(ix, size)| if ix == new { along * EDGE_SHARE } else { along * (1. - EDGE_SHARE) * (size.unwrap_or(spare) / total) })
                    .collect();
                area.set_split_sizes(node, sizes, window, cx);
            });
        })
    }
}

impl Shell {
    /// Shows where a panel dropped on a window edge lands.
    fn edge_preview(&self, side: Placement, cx: &App) -> impl IntoElement {
        let primary = c(cx, "primary");
        let label = match side {
            Placement::Left => "Dock to left edge",
            Placement::Right => "Dock to right edge",
            _ => "Dock to bottom edge",
        };
        let frame = div().absolute().flex().items_center().justify_center();
        match side {
            Placement::Left => frame.left(px(6.)).top(px(6.)).bottom(px(6.)).w(relative(EDGE_SHARE)),
            Placement::Right => frame.right(px(6.)).top(px(6.)).bottom(px(6.)).w(relative(EDGE_SHARE)),
            _ => frame.left(px(6.)).right(px(6.)).bottom(px(6.)).h(relative(EDGE_SHARE)),
        }
        .child(look::pixel_box(primary.opacity(0.28), primary, None))
        .child(div().relative().px(px(14.)).py(px(6.)).child(look::pixel_box(c(cx, "panel"), primary, None)).child(look::ui(label, c(cx, "text"), cx)))
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.global::<Look>();
        let (dark, font) = (look.dark, look.font);
        let logo = if dark { include_str!("../../../.design/assets/logo/logo-dark.svg") } else { include_str!("../../../.design/assets/logo/logo-light.svg") };
        let dragging = cx.has_active_drag();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c(cx, "bg"))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .h(px(44.))
                    .px(px(10.))
                    .bg(c(cx, "raised"))
                    .border_b_2()
                    .border_color(c(cx, "border"))
                    .child(sprite(logo, 32., 26., None))
                    .child(sized_ui("kitten", c(cx, "text"), 20., cx))
                    .child(div().flex_1())
                    .child(button("theme", if dark { "Night" } else { "Day" }, false, cx).on_click(|_, _, cx| {
                        cx.global_mut::<Look>().dark ^= true;
                        cx.refresh_windows();
                    }))
                    .child(button("font", format!("Font: {}", font.label()), false, cx).on_click(|_, _, cx| {
                        let look = cx.global_mut::<Look>();
                        look.font = look.font.next();
                        cx.refresh_windows();
                    }))
                    .child(button("save", "Save layout", false, cx).on_click(cx.listener(|this, _, _, cx| this.save(cx))))
                    .child(button("restore", "Restore", false, cx).on_click(cx.listener(|this, _, window, cx| this.restore(window, cx))))
                    .child(button("reset", "Reset", false, cx).on_click(cx.listener(|this, _, window, cx| this.reset(window, cx)))),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .p(px(6.))
                    .on_drag_move::<DragPanel>(cx.listener(|this, drag: &DragMoveEvent<DragPanel>, _, cx| {
                        let (at, b) = (drag.event.position, drag.bounds);
                        let edge = if !b.contains(&at) {
                            None
                        } else if at.x < b.left() + EDGE {
                            Some(Placement::Left)
                        } else if at.x > b.right() - EDGE {
                            Some(Placement::Right)
                        } else if at.y > b.bottom() - EDGE {
                            Some(Placement::Bottom)
                        } else {
                            None
                        };
                        if this.edge != edge {
                            this.edge = edge;
                            cx.notify();
                        }
                    }))
                    .child(self.area.clone())
                    .when(dragging, |stage| {
                        stage
                            .child(self.edge(Placement::Left))
                            .child(self.edge(Placement::Right))
                            .child(self.edge(Placement::Bottom))
                            .children(self.edge.map(|side| self.edge_preview(side, cx)))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h(px(28.))
                    .px(px(12.))
                    .bg(c(cx, "raised"))
                    .border_t_2()
                    .border_color(c(cx, "border"))
                    .child(code(
                        format!("Scale {:.2}, layout {}", window.scale_factor(), if self.saved.is_some() { "saved" } else { "not saved" }),
                        c(cx, "text"),
                    )),
            )
    }
}

fn main() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        Look::install(cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::centered(None, size(px(1280.), px(800.)), cx)),
            // The window class on Linux. "-dev" lets a window manager rule float test builds
            app_id: Some("api-kitten-dev".into()),
            titlebar: Some(TitlebarOptions { title: Some("API Kitten look test".into()), ..Default::default() }),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            window.on_window_should_close(cx, |_, cx| {
                cx.quit();
                true
            });
            cx.new(|cx| Shell::new(window, cx))
        })
        .detach_and_log_err(cx);
    });
}
