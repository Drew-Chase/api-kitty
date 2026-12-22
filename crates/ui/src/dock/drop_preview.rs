use gpui_kit::{
    AnyElement, App, Bounds, Div, IntoElement, ParentElement, Pixels, Size, Styled, base::Placement, deferred, div,
    point, prelude::FluentBuilder, px, size,
};

use super::tab_bar::TAB_BAR_HEIGHT;
use crate::{
    pixel::{PixelBox, PixelStyled},
    text::subheading,
    theme::ThemeContext,
};

const ZONE_SIZE: f32 = 32.;
const ZONE_STEP: f32 = 38.;
const ZONES_SIZE: f32 = 108.;
const LABEL_BELOW_ZONES: f32 = 150.;

pub(super) fn drop_preview(placement: Option<Placement>, content: Size<Pixels>, cx: &App) -> AnyElement {
    let group = size(content.width, content.height + TAB_BAR_HEIGHT);
    let target = landing_area(placement, group);
    deferred(
        div()
            .absolute()
            .top(-TAB_BAR_HEIGHT)
            .left_0()
            .w(group.width)
            .h(group.height)
            .child(
                landing_mark(cx)
                    .left(target.left())
                    .top(target.top())
                    .w(target.size.width)
                    .h(target.size.height)
                    .child(
                        landing_label(drop_label(placement), cx)
                            .when(placement.is_none(), |label| label.mt(px(LABEL_BELOW_ZONES))),
                    ),
            )
            .child(zones(placement, group, cx)),
    )
    .into_any_element()
}

pub(super) fn landing_mark(cx: &App) -> Div {
    let primary = cx.colors().primary;
    div()
        .absolute()
        .flex()
        .items_center()
        .justify_center()
        .child(PixelBox::new(primary.opacity(0.28), primary))
}

pub(super) fn landing_label(text: &'static str, cx: &App) -> Div {
    let colors = cx.colors();
    div()
        .px(px(14.))
        .py(px(6.))
        .text_color(colors.text)
        .pixel_box(PixelBox::new(colors.panel, colors.primary))
        .child(subheading(text))
}

fn landing_area(placement: Option<Placement>, group: Size<Pixels>) -> Bounds<Pixels> {
    let zero = px(0.);
    let (half_width, half_height) = (group.width / 2., group.height / 2.);
    match placement {
        Some(Placement::Left) => Bounds::new(point(zero, zero), size(half_width, group.height)),
        Some(Placement::Right) => Bounds::new(point(half_width, zero), size(half_width, group.height)),
        Some(Placement::Top) => Bounds::new(point(zero, zero), size(group.width, half_height)),
        Some(Placement::Bottom) => Bounds::new(point(zero, half_height), size(group.width, half_height)),
        None => Bounds::new(point(zero, zero), group),
    }
}

fn drop_label(placement: Option<Placement>) -> &'static str {
    match placement {
        Some(Placement::Left) => "Split left",
        Some(Placement::Right) => "Split right",
        Some(Placement::Top) => "Split up",
        Some(Placement::Bottom) => "Split down",
        None => "Add as tab",
    }
}

fn zones(active: Option<Placement>, group: Size<Pixels>, cx: &App) -> Div {
    let zone = |column: f32, row: f32, placement: Option<Placement>| {
        let colors = cx.colors();
        let (face, mark) = if placement == active {
            (colors.primary, colors.on_primary)
        } else {
            (colors.raised, colors.muted)
        };
        div()
            .absolute()
            .left(px(column * ZONE_STEP))
            .top(px(row * ZONE_STEP))
            .size(px(ZONE_SIZE))
            .child(PixelBox::new(face, colors.control))
            .child(zone_mark(placement).bg(mark))
    };
    div()
        .absolute()
        .left((group.width - px(ZONES_SIZE)) / 2.)
        .top((group.height - px(ZONES_SIZE)) / 2.)
        .size(px(ZONES_SIZE))
        .child(zone(1., 0., Some(Placement::Top)))
        .child(zone(0., 1., Some(Placement::Left)))
        .child(zone(1., 1., None))
        .child(zone(2., 1., Some(Placement::Right)))
        .child(zone(1., 2., Some(Placement::Bottom)))
}

fn zone_mark(placement: Option<Placement>) -> Div {
    let mark = div().absolute();
    let (near, far, long, short) = (px(8.), px(18.), px(16.), px(6.));
    match placement {
        Some(Placement::Left) => mark.left(near).top(near).w(short).h(long),
        Some(Placement::Right) => mark.left(far).top(near).w(short).h(long),
        Some(Placement::Top) => mark.left(near).top(near).w(long).h(short),
        Some(Placement::Bottom) => mark.left(near).top(far).w(long).h(short),
        None => mark.left(near).top(near).size(long),
    }
}

#[cfg(test)]
#[path = "../../tests/dock/drop_preview.rs"]
mod tests;
