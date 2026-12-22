use gpui_kit::{
    App, Bounds, Hsla, IntoElement, ParentElement, Pixels, RenderOnce, Styled, Window, canvas, div, fill, point,
    prelude::FluentBuilder, px, size,
};

use crate::theme::ThemeContext;

pub const STROKE: Pixels = px(2.);
pub const CONTROL_HEIGHT: Pixels = px(32.);
pub const SHADOW_OFFSET: (Pixels, Pixels) = (px(6.), px(8.));

const RING_GAP: Pixels = px(3.);

#[derive(Clone, Copy, PartialEq)]
enum Edge {
    Flat,
    Raised(Hsla),
    Pressed(Hsla),
}

#[derive(Clone, IntoElement)]
pub struct PixelBox {
    face: Hsla,
    border: Hsla,
    edge: Edge,
    shadow: Option<Hsla>,
}

impl PixelBox {
    pub fn new(face: Hsla, border: Hsla) -> Self {
        Self {
            face,
            border,
            edge: Edge::Flat,
            shadow: None,
        }
    }

    pub fn panel(cx: &App) -> Self {
        Self::new(cx.colors().panel, cx.colors().border)
    }

    pub fn sunken(cx: &App) -> Self {
        Self::new(cx.colors().sunken, cx.colors().control)
    }

    pub fn overlay(cx: &App) -> Self {
        Self::new(cx.colors().panel, cx.colors().control).shadow(cx.colors().shadow)
    }

    pub fn raised(mut self, strip: Hsla) -> Self {
        self.edge = Edge::Raised(strip);
        self
    }

    pub fn pressed(mut self, strip: Hsla) -> Self {
        self.edge = Edge::Pressed(strip);
        self
    }

    pub fn shadow(mut self, color: Hsla) -> Self {
        self.shadow = Some(color);
        self
    }

    pub(crate) fn with_border(mut self, border: Hsla) -> Self {
        self.border = border;
        self
    }

    fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        if let Some(shadow) = self.shadow {
            paint_shadow(bounds, shadow, window);
        }
        paint_notched_border(bounds, self.border, window);
        let face = bounds.inset(STROKE);
        window.paint_quad(fill(face, self.face));
        match self.edge {
            Edge::Flat => {}
            Edge::Raised(strip) => {
                let top = point(face.left(), face.bottom() - STROKE);
                window.paint_quad(fill(Bounds::new(top, size(face.size.width, STROKE)), strip));
            }
            Edge::Pressed(strip) => {
                window.paint_quad(fill(Bounds::new(face.origin, size(face.size.width, STROKE)), strip));
            }
        }
    }
}

impl RenderOnce for PixelBox {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        canvas(|_, _, _| (), move |bounds, _, window, _| self.paint(bounds, window))
            .absolute()
            .inset_0()
    }
}

fn paint_shadow(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let (right, down) = SHADOW_OFFSET;
    let shadow = Bounds::new(bounds.origin + point(right, down), bounds.size);
    window.paint_quad(fill(shadow, color));
}

fn paint_notched_border(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let across = size(bounds.size.width - STROKE * 2., STROKE);
    let down = size(STROKE, bounds.size.height - STROKE * 2.);
    let bars = [
        Bounds::new(point(bounds.left() + STROKE, bounds.top()), across),
        Bounds::new(point(bounds.left() + STROKE, bounds.bottom() - STROKE), across),
        Bounds::new(point(bounds.left(), bounds.top() + STROKE), down),
        Bounds::new(point(bounds.right() - STROKE, bounds.top() + STROKE), down),
    ];
    for bar in bars {
        window.paint_quad(fill(bar, color));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FocusRing {
    Outside,
    Inside,
}

impl FocusRing {
    pub fn when(self, visible: bool, cx: &App) -> Option<impl IntoElement> {
        let offset = match self {
            Self::Outside => -(RING_GAP + STROKE),
            Self::Inside => px(0.),
        };
        visible.then(|| {
            div()
                .absolute()
                .inset(offset)
                .border_2()
                .border_color(cx.colors().accent)
        })
    }
}

pub trait PixelStyled: Styled + ParentElement + FluentBuilder + Sized {
    fn pixel_box(self, pixel_box: PixelBox) -> Self {
        self.relative().child(pixel_box)
    }

    fn line_below(self, cx: &App) -> Self {
        self.border_b_2().border_color(cx.colors().border)
    }

    fn line_above(self, cx: &App) -> Self {
        self.border_t_2().border_color(cx.colors().border)
    }

    fn line_right(self, cx: &App) -> Self {
        self.border_r_2().border_color(cx.colors().border)
    }

    fn selection_bar(self, visible: bool, cx: &App) -> Self {
        self.when(visible, |element| {
            element.relative().child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(4.))
                    .bg(cx.colors().primary),
            )
        })
    }
}

impl<E: Styled + ParentElement + FluentBuilder> PixelStyled for E {}

pub fn unsaved_marker(cx: &App) -> impl IntoElement {
    div().flex_none().size(px(6.)).bg(cx.colors().accent)
}
