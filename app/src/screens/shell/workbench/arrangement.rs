use serde::{Deserialize, Serialize};

use super::PanelKind;
use crate::state::OperationKey;

const EDGE_SHARE: f32 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Row,
    Column,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Bottom,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Slot {
    Panel(PanelKind),
    #[serde(with = "operation")]
    Request(OperationKey),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Part {
    pub size: f32,
    pub content: Arrangement,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Arrangement {
    Split { direction: Direction, parts: Vec<Part> },
    Tabs { slots: Vec<Slot>, active: usize },
}

mod operation {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    use crate::state::OperationKey;

    pub fn serialize<S: Serializer>(key: &OperationKey, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(key)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<OperationKey, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(|_| D::Error::custom("this is not an operation"))
    }
}

impl Slot {
    pub fn request(&self) -> Option<&OperationKey> {
        match self {
            Self::Request(key) => Some(key),
            Self::Panel(_) => None,
        }
    }

    fn is_for_requests(&self) -> bool {
        matches!(self, Self::Request(_) | Self::Panel(PanelKind::Requests))
    }
}

impl Arrangement {
    pub fn tabs(kinds: impl IntoIterator<Item = PanelKind>) -> Self {
        Self::Tabs {
            slots: kinds.into_iter().map(Slot::Panel).collect(),
            active: 0,
        }
    }

    pub fn row(parts: impl IntoIterator<Item = (f32, Self)>) -> Self {
        Self::split(Direction::Row, parts)
    }

    pub fn column(parts: impl IntoIterator<Item = (f32, Self)>) -> Self {
        Self::split(Direction::Column, parts)
    }

    fn split(direction: Direction, parts: impl IntoIterator<Item = (f32, Self)>) -> Self {
        let parts = parts.into_iter().map(|(size, content)| Part { size, content });
        Self::Split {
            direction,
            parts: parts.collect(),
        }
    }

    pub fn groups(&self) -> Vec<(&[Slot], usize)> {
        match self {
            Self::Tabs { slots, active } => vec![(slots, *active)],
            Self::Split { parts, .. } => parts.iter().flat_map(|part| part.content.groups()).collect(),
        }
    }

    pub fn slots(&self) -> impl Iterator<Item = &Slot> {
        self.groups().into_iter().flat_map(|(slots, _)| slots)
    }

    pub fn contains(&self, kind: PanelKind) -> bool {
        self.slots().any(|slot| *slot == Slot::Panel(kind))
    }

    pub fn shows(&self, wanted: &Slot) -> bool {
        self.shown().any(|slot| slot == wanted)
    }

    pub fn shown(&self) -> impl Iterator<Item = &Slot> {
        self.groups()
            .into_iter()
            .filter_map(|(slots, active)| slots.get(active))
    }

    pub fn keep(self, keeps: &impl Fn(&Slot) -> bool) -> Option<Self> {
        match self {
            Self::Tabs { slots, active } => {
                let kept_before = slots.iter().take(active).filter(|slot| keeps(slot)).count();
                let slots: Vec<_> = slots.into_iter().filter(keeps).collect();
                let active = kept_before.min(slots.len().checked_sub(1)?);
                Some(Self::Tabs { slots, active })
            }
            Self::Split { direction, parts } => join_kept(direction, parts, |content| content.keep(keeps)),
        }
    }

    pub fn without(self, kind: PanelKind) -> Option<Self> {
        self.keep(&|slot| *slot != Slot::Panel(kind))
    }

    pub fn with_requests_together(self) -> Option<Self> {
        self.gather_requests(&mut false)
    }

    fn gather_requests(self, has_home: &mut bool) -> Option<Self> {
        match self {
            Self::Tabs { slots, active } => {
                let mut kept = Vec::with_capacity(slots.len());
                let mut shown = 0;
                for (index, slot) in slots.into_iter().enumerate() {
                    if !slot.is_for_requests() {
                        kept.push(slot);
                    } else if !*has_home {
                        *has_home = true;
                        kept.push(Slot::Panel(PanelKind::Requests));
                    }
                    if index == active {
                        shown = kept.len().saturating_sub(1);
                    }
                }
                let last = kept.len().checked_sub(1)?;
                Some(Self::Tabs {
                    slots: kept,
                    active: shown.min(last),
                })
            }
            Self::Split { direction, parts } => {
                join_kept(direction, parts, |content| content.gather_requests(has_home))
            }
        }
    }

    pub fn with_requests(self, requests: &[Slot], shown: usize) -> Self {
        let Some(last) = requests.len().checked_sub(1) else {
            return self;
        };
        self.map_groups(&|slots, active| {
            let home = Slot::Panel(PanelKind::Requests);
            let Some(index) = slots.iter().position(|slot| *slot == home) else {
                return active;
            };
            slots.splice(index..=index, requests.iter().cloned());
            match active {
                active if active < index => active,
                active if active == index => index + shown.min(last),
                active => active + last,
            }
        })
    }

    pub fn with_tab_beside(self, neighbors: &[PanelKind], kind: PanelKind) -> Self {
        self.map_groups(&|slots, active| {
            let is_neighbor = |slot: &Slot| matches!(slot, Slot::Panel(other) if neighbors.contains(other));
            if !slots.iter().any(is_neighbor) {
                return active;
            }
            slots.push(Slot::Panel(kind));
            slots.len() - 1
        })
    }

    fn map_groups(self, change: &impl Fn(&mut Vec<Slot>, usize) -> usize) -> Self {
        match self {
            Self::Tabs { mut slots, active } => {
                let active = change(&mut slots, active);
                Self::Tabs { slots, active }
            }
            Self::Split { direction, parts } => {
                let parts = parts.into_iter().map(|part| Part {
                    content: part.content.map_groups(change),
                    ..part
                });
                Self::Split {
                    direction,
                    parts: parts.collect(),
                }
            }
        }
    }

    pub fn only_request_group(&self) -> Option<(Vec<Slot>, usize)> {
        let has_requests = |(slots, _): &(&[Slot], usize)| slots.iter().any(Slot::is_for_requests);
        let mut groups = self.groups().into_iter().filter(has_requests);
        let (slots, active) = groups.next()?;
        if groups.next().is_some() {
            return None;
        }
        let shown = slots.iter().take(active).filter(|slot| slot.is_for_requests()).count();
        let requests = slots.iter().filter(|slot| slot.is_for_requests()).cloned();
        Some((requests.collect(), shown))
    }

    pub fn has_same_shape(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Tabs { slots, .. }, Self::Tabs { slots: others, .. }) => slots == others,
            (
                Self::Split { direction, parts },
                Self::Split {
                    direction: other_direction,
                    parts: others,
                },
            ) => {
                let mut pairs = parts.iter().zip(others);
                direction == other_direction
                    && parts.len() == others.len()
                    && pairs.all(|(part, other)| part.content.has_same_shape(&other.content))
            }
            _ => false,
        }
    }

    pub fn with_edge(self, side: Side, kind: PanelKind) -> Self {
        let rest = Part {
            size: 1. - EDGE_SHARE,
            content: self,
        };
        let added = Part {
            size: EDGE_SHARE,
            content: Self::tabs([kind]),
        };
        match side {
            Side::Left => Self::Split {
                direction: Direction::Row,
                parts: flatten(Direction::Row, vec![added, rest]),
            },
            Side::Right => Self::Split {
                direction: Direction::Row,
                parts: flatten(Direction::Row, vec![rest, added]),
            },
            Side::Bottom => Self::Split {
                direction: Direction::Column,
                parts: flatten(Direction::Column, vec![rest, added]),
            },
        }
    }
}

fn join_kept(
    direction: Direction,
    parts: Vec<Part>,
    mut keep: impl FnMut(Arrangement) -> Option<Arrangement>,
) -> Option<Arrangement> {
    let kept = parts.into_iter().filter_map(|part| {
        let content = keep(part.content)?;
        Some(Part { content, ..part })
    });
    let mut parts = flatten(direction, kept.collect());
    if parts.len() > 1 {
        return Some(Arrangement::Split { direction, parts });
    }
    parts.pop().map(|part| part.content)
}

fn flatten(direction: Direction, parts: Vec<Part>) -> Vec<Part> {
    let mut flat = Vec::with_capacity(parts.len());
    for Part { size, content } in parts {
        match content {
            Arrangement::Split {
                direction: inner,
                parts,
            } if inner == direction => {
                let total: f32 = parts.iter().map(|part| part.size).sum();
                flat.extend(parts.into_iter().map(|part| Part {
                    size: size * part.size / total,
                    ..part
                }));
            }
            content => flat.push(Part { size, content }),
        }
    }
    flat
}

#[cfg(test)]
#[path = "../../../../tests/screens/shell/workbench/arrangement.rs"]
mod tests;
