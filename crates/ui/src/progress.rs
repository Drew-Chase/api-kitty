use std::time::Duration;

use gpui_kit::{
    App, Bounds, ContentMask, Context, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderOnce, Role, StatefulInteractiveElement, Styled, Task, Window, canvas, div, fill, point, px, size,
};

use crate::{
    pixel::{PixelBox, PixelStyled, STROKE},
    theme::ThemeContext,
};

const WIDTH: f32 = 180.;
const HEIGHT: f32 = 16.;
const BLOCK: f32 = 8.;
const BLOCK_SPACING: f32 = 12.;
const STEPS: u32 = 6;
const STEP_TIME: Duration = Duration::from_millis(200);
const RUNNER_SHARE: f32 = 0.6;
const RUNNER_START: f32 = -0.6;
const RUNNER_TRAVEL: f32 = 1.7;
const RESTING_STEP: u32 = 3;

struct Ticker {
    step: u32,
    _ticking: Task<()>,
}

impl Ticker {
    fn new(cx: &mut Context<Self>) -> Self {
        let ticking = cx.spawn(async move |ticker, cx| {
            loop {
                cx.background_executor().timer(STEP_TIME).await;
                let advanced = ticker.update(cx, |ticker, cx| {
                    ticker.step = (ticker.step + 1) % STEPS;
                    cx.notify();
                });
                if advanced.is_err() {
                    return;
                }
            }
        });
        Self {
            step: 0,
            _ticking: ticking,
        }
    }
}

#[derive(IntoElement)]
pub struct StepProgress {
    id: ElementId,
    fraction: Option<f32>,
}

impl StepProgress {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            fraction: None,
        }
    }

    pub fn fraction(mut self, fraction: f32) -> Self {
        self.fraction = Some(fraction.clamp(0., 1.));
        self
    }

    fn filled_range(&self, window: &mut Window, cx: &mut App) -> FilledRange {
        if let Some(fraction) = self.fraction {
            return FilledRange {
                start: 0.,
                end: fraction,
            };
        }
        if cx.reduce_motion() {
            return FilledRange::at_step(RESTING_STEP);
        }
        let ticker = window.use_keyed_state((self.id.clone(), "ticker"), cx, |_, cx| Ticker::new(cx));
        FilledRange::at_step(ticker.read(cx).step)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct FilledRange {
    start: f32,
    end: f32,
}

impl FilledRange {
    fn at_step(step: u32) -> Self {
        let start = RUNNER_SHARE * (RUNNER_START + RUNNER_TRAVEL * step as f32 / STEPS as f32);
        Self {
            start,
            end: start + RUNNER_SHARE,
        }
    }

    fn paint(self, track: Bounds<Pixels>, color: Hsla, window: &mut Window) {
        let left = track.left() + track.size.width * self.start;
        let right = (track.left() + track.size.width * self.end).min(track.right());
        let visible = Bounds::from_corners(track.origin, point(right.max(track.left()), track.bottom()));
        window.with_content_mask(Some(ContentMask { bounds: visible }), |window| {
            let mut block = left;
            while block < right {
                window.paint_quad(fill(
                    Bounds::new(point(block, track.top()), size(px(BLOCK), track.size.height)),
                    color,
                ));
                block += px(BLOCK_SPACING);
            }
        });
    }
}

impl RenderOnce for StepProgress {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let filled = self.filled_range(window, cx);
        let color = cx.colors().primary;
        div()
            .id(self.id)
            .role(Role::ProgressIndicator)
            .flex_none()
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .p(STROKE)
            .pixel_box(PixelBox::sunken(cx))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| filled.paint(bounds, color, window),
                )
                .size_full(),
            )
    }
}

#[cfg(test)]
#[path = "../tests/progress.rs"]
mod tests;
