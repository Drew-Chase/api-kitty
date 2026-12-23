use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::PanelKind;
use super::arrangement::{Arrangement, Slot};
use crate::state::View;

const VERSION: u32 = 1;
const DEEPEST_SPLIT: usize = 8;

#[derive(Serialize, Deserialize)]
struct SavedLayout {
    version: u32,
    spec: Option<PathBuf>,
    layout: Arrangement,
}

#[derive(Debug, PartialEq)]
pub struct RestoredLayout {
    pub spec: Option<PathBuf>,
    pub layout: Arrangement,
}

pub fn default_layout(view: View) -> Arrangement {
    use PanelKind::*;
    match view {
        View::Send => Arrangement::row([(268., Arrangement::tabs([Explorer])), (1108., send_area())]),
        View::Endpoints => Arrangement::row([
            (266., Arrangement::tabs([Explorer])),
            (643., Arrangement::tabs([EndpointEditor])),
            (467., Arrangement::tabs([SpecPreview])),
        ]),
        View::Schemas => Arrangement::row([
            (252., Arrangement::tabs([Schemas])),
            (684., Arrangement::tabs([Schema])),
            (440., Arrangement::tabs([Example])),
        ]),
        View::Source => Arrangement::row([(268., Arrangement::tabs([Explorer])), (1108., source_area())]),
        View::Servers => Arrangement::row([
            (266., Arrangement::tabs([Explorer])),
            (576., Arrangement::tabs([Servers])),
            (534., Arrangement::tabs([Auth])),
        ]),
    }
}

fn send_area() -> Arrangement {
    use PanelKind::*;
    let request_and_response = Arrangement::row([
        (576., Arrangement::tabs([Requests])),
        (532., Arrangement::tabs([Response, Docs])),
    ]);
    Arrangement::column([
        (588., request_and_response),
        (236., Arrangement::tabs([History, Problems])),
    ])
}

fn source_area() -> Arrangement {
    use PanelKind::*;
    let source_and_form = Arrangement::row([(685., Arrangement::tabs([Source])), (423., Arrangement::tabs([Form]))]);
    Arrangement::column([(637., source_and_form), (187., Arrangement::tabs([Problems, History]))])
}

pub fn write_layout(spec: Option<&Path>, layout: Arrangement) -> Option<Value> {
    let saved = SavedLayout {
        version: VERSION,
        spec: spec.map(Path::to_owned),
        layout,
    };
    serde_json::to_value(saved).ok()
}

pub fn read_layout(view: View, saved: Value) -> Option<RestoredLayout> {
    if saved.get("version")?.as_u64()? != u64::from(VERSION) {
        return None;
    }
    let saved: SavedLayout = serde_json::from_value(saved).ok()?;
    let SavedLayout { spec, layout, .. } = saved;
    fits(&layout, view).then_some(RestoredLayout { spec, layout })
}

fn fits(layout: &Arrangement, view: View) -> bool {
    if !is_well_formed(layout, 0) || has_repeated_slot(layout) {
        return false;
    }
    let Some(together) = layout.clone().with_requests_together() else {
        return false;
    };
    let found = kinds(&together);
    let expected = kinds(&default_layout(view));
    let belongs = |kind: &PanelKind| kind.is_tool() || expected.contains(kind);
    let has_required = expected.iter().all(|kind| kind.can_hide() || found.contains(kind));
    has_required && found.iter().all(belongs)
}

fn has_repeated_slot(layout: &Arrangement) -> bool {
    let slots: Vec<_> = layout.slots().collect();
    let mut positions = slots.iter().enumerate();
    positions.any(|(index, slot)| slots[..index].contains(slot))
}

pub fn kinds(layout: &Arrangement) -> Vec<PanelKind> {
    layout.slots().filter_map(kind_of).collect()
}

fn kind_of(slot: &Slot) -> Option<PanelKind> {
    match slot {
        Slot::Panel(kind) => Some(*kind),
        Slot::Request(_) => None,
    }
}

fn is_well_formed(layout: &Arrangement, depth: usize) -> bool {
    match layout {
        Arrangement::Tabs { slots, active } => *active < slots.len(),
        Arrangement::Split { parts, .. } => {
            let is_sound = |size: f32| size.is_finite() && size > 0.;
            depth < DEEPEST_SPLIT
                && !parts.is_empty()
                && parts
                    .iter()
                    .all(|part| is_sound(part.size) && is_well_formed(&part.content, depth + 1))
        }
    }
}

pub fn with_panel(current: &Arrangement, kind: PanelKind, remembered: &Arrangement) -> Arrangement {
    if let Some(restored) = put_back(current, kind, remembered) {
        return restored;
    }
    let neighbors = neighbors_of(kind, remembered);
    let beside = current.clone().with_tab_beside(&neighbors, kind);
    if beside.contains(kind) {
        beside
    } else {
        current.clone().with_edge(kind.side(), kind)
    }
}

fn neighbors_of(kind: PanelKind, layout: &Arrangement) -> Vec<PanelKind> {
    let mut groups = layout.groups().into_iter();
    let group = groups.find(|(slots, _)| slots.contains(&Slot::Panel(kind)));
    let slots = group.map(|(slots, _)| slots).unwrap_or_default();
    slots
        .iter()
        .filter_map(kind_of)
        .filter(|neighbor| *neighbor != kind)
        .collect()
}

fn put_back(current: &Arrangement, kind: PanelKind, remembered: &Arrangement) -> Option<Arrangement> {
    let current_together = current.clone().with_requests_together()?;
    let is_present = |slot: &Slot| *slot == Slot::Panel(kind) || current_together.slots().any(|other| other == slot);
    let candidate = remembered.clone().with_requests_together()?.keep(&is_present)?;
    if !candidate.contains(kind) || !candidate.clone().without(kind)?.has_same_shape(&current_together) {
        return None;
    }
    if !current_together.contains(PanelKind::Requests) {
        return Some(candidate);
    }
    let (requests, shown) = current.only_request_group()?;
    Some(candidate.with_requests(&requests, shown))
}

#[cfg(test)]
#[path = "../../../../tests/screens/shell/workbench/layouts.rs"]
mod tests;
