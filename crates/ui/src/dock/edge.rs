use gpui_kit::{
    App, Bounds, Entity, Pixels, Point, Window,
    base::{
        Placement,
        dock::{DockArea, DockPlacement, InsertTarget, PaneRef, PanelId},
    },
    px,
};

pub(super) const EDGE_SHARE: f32 = 0.25;
pub(super) const EDGE_DEPTH: Pixels = px(14.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowEdge {
    Left,
    Right,
    Bottom,
}

impl WindowEdge {
    pub const ALL: [Self; 3] = [Self::Left, Self::Right, Self::Bottom];

    pub(super) fn at(position: Point<Pixels>, stage: Bounds<Pixels>) -> Option<Self> {
        if !stage.contains(&position) {
            None
        } else if position.x < stage.left() + EDGE_DEPTH {
            Some(Self::Left)
        } else if position.x > stage.right() - EDGE_DEPTH {
            Some(Self::Right)
        } else if position.y > stage.bottom() - EDGE_DEPTH {
            Some(Self::Bottom)
        } else {
            None
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "Dock to left edge",
            Self::Right => "Dock to right edge",
            Self::Bottom => "Dock to bottom edge",
        }
    }

    fn placement(self) -> Placement {
        match self {
            Self::Left => Placement::Left,
            Self::Right => Placement::Right,
            Self::Bottom => Placement::Bottom,
        }
    }
}

pub fn dock_to_edge(area: &Entity<DockArea>, panel: PanelId, edge: WindowEdge, window: &mut Window, cx: &mut App) {
    area.update(cx, |area, cx| {
        let Some(root) = area.layout(DockPlacement::Center).map(|tree| tree.root().id()) else {
            return;
        };
        let bounds = area.bounds().size;
        let length = if edge == WindowEdge::Bottom {
            bounds.height
        } else {
            bounds.width
        };
        let target = InsertTarget::Split {
            node: root,
            placement: edge.placement(),
            size: Some(length * EDGE_SHARE),
        };
        area.move_panel(panel, target, window, cx);
        let Some(root) = area.layout(DockPlacement::Center).map(|tree| tree.root()) else {
            return;
        };
        let PaneRef::Split { sizes, .. } = root.kind() else {
            return;
        };
        let docked = if edge == WindowEdge::Left {
            0
        } else {
            sizes.len().saturating_sub(1)
        };
        let (node, sizes) = (root.id(), sizes_with_docked(sizes, docked, length));
        area.set_split_sizes(node, sizes, window, cx);
    });
}

fn sizes_with_docked(sizes: &[Option<Pixels>], docked: usize, length: Pixels) -> Vec<Pixels> {
    let neighbors = || {
        sizes
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != docked)
            .map(|(_, size)| *size)
    };
    let known = neighbors().flatten().fold(px(0.), |total, size| total + size);
    let unknown = neighbors().filter(Option::is_none).count().max(1) as f32;
    let fallback = (length - known).max(px(1.)) / unknown;
    let total = neighbors().fold(px(0.), |total, size| total + size.unwrap_or(fallback));
    sizes
        .iter()
        .enumerate()
        .map(|(index, size)| {
            if index == docked {
                length * EDGE_SHARE
            } else {
                length * (1. - EDGE_SHARE) * (size.unwrap_or(fallback) / total)
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "../../tests/dock/edge.rs"]
mod tests;
