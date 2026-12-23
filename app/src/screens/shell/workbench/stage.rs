use std::collections::HashMap;
use std::time::Duration;

use gpui_kit::{
    AppContext, Axis, Context, Entity, IsZero, Subscription, Task, Window,
    base::dock::{DockArea, DockEvent, DockLayout, DockPlacement, PaneNode, PaneRef, PanelId, PanelState},
    px,
};
use kitten_ui::dock::{DockStage, dock_area};
use serde_json::Value;

use super::arrangement::{Arrangement, Direction, Part, Slot};
use super::layouts::{default_layout, write_layout};
use super::{PanelKind, Workbench};
use crate::state::View;

const SAVE_DELAY: Duration = Duration::from_millis(500);

pub struct Stage {
    pub area: Entity<DockArea>,
    pub dock: Entity<DockStage>,
    pub arrangement: Arrangement,
    pub before_hiding: HashMap<PanelKind, Arrangement>,
    saving: Option<Task<()>>,
    saved: Option<Value>,
    _events: Subscription,
}

impl Workbench {
    pub(super) fn build_stage(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        let Some(layouts) = &mut self.layouts else { return };
        if self.stages.contains_key(&view) {
            return;
        }
        let arrangement = match layouts.remove(&view) {
            Some(restored) => self.reopen_requests(view, restored, cx),
            None => default_layout(view),
        };
        let arrangement = self.arrangement_with_requests(arrangement, cx);
        let layout = self.dock_layout(&arrangement, window, cx);
        let area = dock_area(view.name(), None, self.tab_menus(cx), window, cx);
        area.update(cx, |area, cx| {
            area.set_center_emptiable(true, window, cx);
            area.set_center(layout, window, cx);
        });
        let events = cx.subscribe_in(&area, window, move |workbench, _, event, window, cx| {
            if matches!(event, DockEvent::LayoutChanged) {
                workbench.layout_changed(view, window, cx);
            }
        });
        let stage = Stage {
            dock: cx.new(|cx| DockStage::new(area.clone(), cx)),
            area,
            arrangement,
            before_hiding: HashMap::new(),
            saving: None,
            saved: None,
            _events: events,
        };
        self.stages.insert(view, stage);
    }

    pub(super) fn rebuild(
        &mut self,
        view: View,
        arrangement: Arrangement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let layout = self.dock_layout(&arrangement, window, cx);
        let Some(stage) = self.stages.get_mut(&view) else {
            return;
        };
        stage.arrangement = arrangement;
        stage.area.update(cx, |area, cx| {
            area.set_zoomed_out(window, cx);
            area.set_center(layout, window, cx);
        });
    }

    fn dock_layout(&mut self, arrangement: &Arrangement, window: &mut Window, cx: &mut Context<Self>) -> DockLayout {
        match arrangement {
            Arrangement::Tabs { slots, active } => {
                let mut tabs = DockLayout::tabs();
                for slot in slots {
                    if let Some(panel) = self.panel_in(slot, window, cx) {
                        tabs = tabs.panel_view(panel.view, cx);
                    }
                }
                tabs.active_index(*active)
            }
            Arrangement::Split { direction, parts } => {
                let mut split = match direction {
                    Direction::Row => DockLayout::h_split(),
                    Direction::Column => DockLayout::v_split(),
                };
                for part in parts {
                    split = split.child(self.dock_layout(&part.content, window, cx), Some(px(part.size)));
                }
                split
            }
        }
    }

    pub(super) fn capture(&self, view: View, cx: &Context<Self>) -> Option<Arrangement> {
        let area = self.stages.get(&view)?.area.read(cx);
        let measured = area.dump(cx).center;
        let root = area.layout(DockPlacement::Center)?.root();
        read_node(root, &measured, &|panel| self.slot_of(panel))?.keep(&|_| true)
    }

    fn layout_changed(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        if view == View::Send {
            self.follow_request_tabs(window, cx);
        }
        if let Some(arrangement) = self.capture(view, cx)
            && let Some(stage) = self.stages.get_mut(&view)
        {
            stage.arrangement = arrangement;
            stage.saving = Some(cx.spawn(async move |workbench, cx| {
                cx.background_executor().timer(SAVE_DELAY).await;
                let _ = workbench.update(cx, |workbench, cx| workbench.save_stage(view, cx));
            }));
        }
        cx.notify();
    }

    fn save_stage(&mut self, view: View, cx: &mut Context<Self>) {
        let captured = self.capture(view, cx);
        let spec = self
            .document
            .as_ref()
            .map(|document| document.read(cx).path().map(ToOwned::to_owned));
        let Some(stage) = self.stages.get_mut(&view) else {
            return;
        };
        if let Some(finished) = stage.saving.take() {
            finished.detach();
        }
        let was_drawn = !stage.area.read(cx).bounds().size.is_zero();
        let (Some(spec), Some(captured)) = (spec, captured.filter(|_| was_drawn)) else {
            return;
        };
        let Some(layout) = write_layout(spec.as_deref(), captured) else {
            return;
        };
        if stage.saved.as_ref() == Some(&layout) {
            return;
        }
        stage.saved = Some(layout.clone());
        let workspace = self.state.workspace.clone();
        workspace.update(cx, |workspace, cx| workspace.save_layout(view, layout, cx));
    }

    pub(super) fn save_before_quitting(&mut self, cx: &mut Context<Self>) -> impl Future<Output = ()> + use<> {
        let unsaved = self.stages.iter().filter(|(_, stage)| stage.saving.is_some());
        let unsaved: Vec<_> = unsaved.map(|(view, _)| *view).collect();
        for view in unsaved {
            self.save_stage(view, cx);
        }
        let workspace = self.state.workspace.clone();
        let written = workspace.update(cx, |workspace, cx| workspace.load_layout(View::Send, cx));
        async move {
            written.await;
        }
    }

    pub(super) fn redraw_tabs(&self, cx: &mut Context<Self>) {
        if let Some(stage) = self.stages.get(&self.view) {
            stage.area.update(cx, |_, cx| cx.notify());
        }
    }
}

fn read_node(
    node: &PaneNode,
    measured: &PanelState,
    slot_of: &impl Fn(PanelId) -> Option<Slot>,
) -> Option<Arrangement> {
    match node.kind() {
        PaneRef::Tabs { panels, active_ix } => Some(Arrangement::Tabs {
            slots: panels.iter().filter_map(|panel| slot_of(*panel)).collect(),
            active: active_ix,
        }),
        PaneRef::Split { axis, children, .. } => {
            let sizes = measured.info.sizes()?;
            let children = children.iter().zip(&measured.children).zip(sizes);
            let parts = children.map(|((child, measured), size)| {
                Some(Part {
                    size: f32::from(*size),
                    content: read_node(child, measured, slot_of)?,
                })
            });
            Some(Arrangement::Split {
                direction: if axis == Axis::Horizontal {
                    Direction::Row
                } else {
                    Direction::Column
                },
                parts: parts.collect::<Option<_>>()?,
            })
        }
    }
}
