use std::rc::Rc;
use std::time::Duration;

use gpui_kit::{
    AnyWindowHandle, App, Bounds, Context, DisplayId, Pixels, PlatformDisplay, Size, Subscription, Task, Window,
    WindowBounds, point, px, size,
};
use kitten_storage::{WindowPlacement, WindowState};

use crate::state::AppState;

pub const MIN_SIZE: Size<Pixels> = size(px(800.), px(600.));
const DEFAULT_SIZE: Size<Pixels> = size(px(1280.), px(720.));
const SAVE_DELAY: Duration = Duration::from_millis(500);

pub struct Opening {
    pub bounds: WindowBounds,
    pub display: Option<DisplayId>,
}

impl Opening {
    pub fn new(saved: Option<WindowPlacement>, cx: &App) -> Self {
        let last_display = saved.and_then(|saved| find_display(&saved, cx));
        let is_known = last_display.is_some();
        let display = last_display.or_else(|| cx.primary_display());
        let wanted = saved.map_or(DEFAULT_SIZE, |saved| size(px(saved.width), px(saved.height)));
        let fitting = match &display {
            Some(display) => wanted.min(&display.visible_bounds().size).max(&MIN_SIZE),
            None => wanted.max(&MIN_SIZE),
        };
        let display_id = display.as_ref().map(|display| display.id());
        let bounds = saved
            .filter(|_| is_known)
            .zip(display)
            .and_then(|(saved, display)| on_display(saved, fitting, display.bounds()))
            .unwrap_or_else(|| Bounds::centered(display_id, fitting, cx));
        let bounds = match saved.map_or(WindowState::Normal, |saved| saved.state) {
            WindowState::Normal => WindowBounds::Windowed(bounds),
            WindowState::Maximized => WindowBounds::Maximized(bounds),
            WindowState::Fullscreen => WindowBounds::Fullscreen(bounds),
        };
        Self {
            bounds,
            display: display_id,
        }
    }
}

fn find_display(saved: &WindowPlacement, cx: &App) -> Option<Rc<dyn PlatformDisplay>> {
    let wanted = saved.display?;
    let mut displays = cx.displays().into_iter();
    displays.find(|display| display.uuid().is_ok_and(|uuid| uuid == wanted))
}

fn on_display(saved: WindowPlacement, size: Size<Pixels>, display: Bounds<Pixels>) -> Option<Bounds<Pixels>> {
    let origin = point(px(saved.x), px(saved.y).max(display.top()));
    let bounds = Bounds::new(origin, size);
    display.contains(&bounds.center()).then_some(bounds)
}

pub struct WindowKeeper {
    state: AppState,
    window: AnyWindowHandle,
    saved: Option<WindowPlacement>,
    saving: Option<Task<()>>,
    _subscriptions: [Subscription; 2],
}

impl WindowKeeper {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            state,
            window: window.window_handle(),
            saved: None,
            saving: None,
            _subscriptions: [
                cx.observe_window_bounds(window, Self::save_soon),
                cx.on_app_quit(Self::save_before_quitting),
            ],
        }
    }

    fn save_soon(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.saving = Some(cx.spawn_in(window, async move |keeper, cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            let saved = keeper.update_in(cx, |keeper, window, cx| {
                let placement = placement_of(window, cx);
                keeper.save(placement, cx)
            });
            if let Ok(saved) = saved {
                saved.await;
            }
        }));
    }

    fn save_before_quitting(&mut self, cx: &mut Context<Self>) -> impl Future<Output = ()> + use<> {
        let placement = self.window.update(cx, |_, window, cx| placement_of(window, cx));
        self.save(placement.ok().flatten(), cx)
    }

    fn save(&mut self, placement: Option<WindowPlacement>, cx: &App) -> impl Future<Output = ()> + use<> {
        let changed = placement.filter(|placement| self.saved != Some(*placement));
        let saving = changed.map(|placement| {
            self.saved = Some(placement);
            self.state.save_window(placement, cx)
        });
        async move {
            if let Some(saving) = saving {
                saving.await;
            }
        }
    }
}

fn placement_of(window: &Window, cx: &App) -> Option<WindowPlacement> {
    let forgets_state = cfg!(windows) && !window.visibility().is_visible();
    if forgets_state {
        return None;
    }
    let placement = window.inner_window_bounds();
    let bounds = placement.get_bounds();
    Some(WindowPlacement {
        state: match placement {
            WindowBounds::Windowed(_) => WindowState::Normal,
            WindowBounds::Maximized(_) => WindowState::Maximized,
            WindowBounds::Fullscreen(_) => WindowState::Fullscreen,
        },
        x: bounds.origin.x.as_f32(),
        y: bounds.origin.y.as_f32(),
        width: bounds.size.width.as_f32(),
        height: bounds.size.height.as_f32(),
        display: window.display(cx).and_then(|display| display.uuid().ok()),
    })
}

#[cfg(test)]
#[path = "../tests/window_placement.rs"]
mod tests;
