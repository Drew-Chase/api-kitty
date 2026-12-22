use std::{
    any::{Any, TypeId},
    collections::HashMap,
};

use gpui_kit::{
    AnyElement, App, Context, Entity, Global, IntoElement, SharedString, Window,
    base::dock::{Panel, PanelView},
};

use crate::{
    icon::{Icon, icon},
    method::MethodLabel,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PanelMark {
    Icon(Icon),
    Method(SharedString),
}

impl PanelMark {
    pub(super) fn element(&self) -> AnyElement {
        match self {
            Self::Icon(glyph) => icon(*glyph).into_any_element(),
            Self::Method(method) => MethodLabel::new(method).into_any_element(),
        }
    }
}

pub trait PanelFace: Panel {
    fn title(&self, cx: &App) -> SharedString;

    fn mark(&self, _: &App) -> Option<PanelMark> {
        None
    }

    fn is_dirty(&self, _: &App) -> bool {
        false
    }

    fn has_close_button(&self, _: &App) -> bool {
        false
    }

    fn may_close(&mut self, _: &mut Window, _: &mut Context<Self>) -> bool {
        true
    }
}

#[derive(Clone)]
pub(super) struct Face {
    pub(super) title: SharedString,
    pub(super) mark: Option<PanelMark>,
    pub(super) is_dirty: bool,
    pub(super) has_close_button: bool,
}

#[derive(Clone, Copy)]
struct FaceReader {
    read: fn(&dyn Any, &App) -> Option<Face>,
    may_close: fn(&dyn Any, &mut Window, &mut App) -> bool,
}

#[derive(Default)]
struct FaceRegistry(HashMap<TypeId, FaceReader>);

impl Global for FaceRegistry {}

pub(super) fn init(cx: &mut App) {
    cx.set_global(FaceRegistry::default());
}

pub fn register_face<P: PanelFace>(cx: &mut App) {
    let reader = FaceReader {
        read: read_face::<P>,
        may_close: ask_to_close::<P>,
    };
    cx.global_mut::<FaceRegistry>()
        .0
        .insert(TypeId::of::<Entity<P>>(), reader);
}

fn read_face<P: PanelFace>(panel: &dyn Any, cx: &App) -> Option<Face> {
    let panel = panel.downcast_ref::<Entity<P>>()?.read(cx);
    Some(Face {
        title: panel.title(cx),
        mark: panel.mark(cx),
        is_dirty: panel.is_dirty(cx),
        has_close_button: panel.has_close_button(cx),
    })
}

fn ask_to_close<P: PanelFace>(panel: &dyn Any, window: &mut Window, cx: &mut App) -> bool {
    let Some(panel) = panel.downcast_ref::<Entity<P>>() else {
        return true;
    };
    panel.update(cx, |panel, cx| panel.may_close(window, cx))
}

fn reader_of(panel: &dyn PanelView, cx: &App) -> Option<FaceReader> {
    cx.global::<FaceRegistry>().0.get(&panel.as_any().type_id()).copied()
}

pub(super) fn face_of(panel: &dyn PanelView, cx: &App) -> Face {
    reader_of(panel, cx)
        .and_then(|reader| (reader.read)(panel.as_any(), cx))
        .unwrap_or_else(|| Face {
            title: panel.panel_name(cx).into(),
            mark: None,
            is_dirty: false,
            has_close_button: false,
        })
}

pub(super) fn may_close(panel: &dyn PanelView, window: &mut Window, cx: &mut App) -> bool {
    match reader_of(panel, cx) {
        Some(reader) => (reader.may_close)(panel.as_any(), window, cx),
        None => true,
    }
}
