mod workbench;

use gpui_kit::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Subscription, Window};
use kitten_ui::frame;

use crate::screens::welcome::Welcome;
use crate::state::AppState;

pub struct Shell {
    welcome: Entity<Welcome>,
    _appearance: Subscription,
}

impl Shell {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings = state.settings.clone();
        let appearance = cx.observe_window_appearance(window, move |_, _, cx| {
            settings.update(cx, |settings, cx| settings.follow_system_appearance(cx));
        });
        Self {
            _appearance: appearance,
            welcome: cx.new(|cx| Welcome::new(state, window, cx)),
        }
    }
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        frame::root(cx).child(self.welcome.clone())
    }
}
