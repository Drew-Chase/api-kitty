mod appearance;
mod editor;
mod local_data;
mod requests;
mod row;
mod shortcuts;

use gpui_kit::{
    Context, DismissEvent, Entity, EventEmitter, IntoElement, ParentElement, Render, Styled, Subscription, Window,
    component::input::{InputEvent, InputState},
    div, px,
};
use kitten_ui::{pixel::STROKE, prelude::*, scroll, text_field::text_state};

use crate::screens::servers::ForgetDialog;
use crate::state::AppState;

const WIDTH: f32 = 762.;
const HEIGHT: f32 = 510.;
const NAVIGATION_WIDTH: f32 = 178.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Appearance,
    Editor,
    Requests,
    Shortcuts,
    LocalData,
}

impl Page {
    pub const ALL: [Self; 5] = [
        Self::Appearance,
        Self::Editor,
        Self::Requests,
        Self::Shortcuts,
        Self::LocalData,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Editor => "Editor",
            Self::Requests => "Requests",
            Self::Shortcuts => "Shortcuts",
            Self::LocalData => "Local data",
        }
    }
}

pub struct SettingsDialog {
    state: AppState,
    page: Page,
    timeout: Entity<InputState>,
    timeout_error: bool,
    forget: Option<(Entity<ForgetDialog>, Subscription)>,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<DismissEvent> for SettingsDialog {}

impl SettingsDialog {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let seconds = state.settings.read(cx).current().request_timeout_seconds.max(1);
        let timeout = text_state(seconds.to_string(), "30", window, cx);
        let subscriptions = [
            cx.observe(&state.settings, |_, _, cx| cx.notify()),
            cx.observe(&state.workspace, |_, _, cx| cx.notify()),
            cx.subscribe_in(&timeout, window, |dialog, _, event, window, cx| match event {
                InputEvent::Change => dialog.keep_timeout(cx),
                InputEvent::Blur => dialog.show_timeout(window, cx),
                _ => {}
            }),
        ];
        Self {
            state,
            page: Page::default(),
            timeout,
            timeout_error: false,
            forget: None,
            _subscriptions: subscriptions,
        }
    }

    pub fn show_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        cx.notify();
    }

    fn change(&self, change: impl FnOnce(&mut kitten_storage::Settings), cx: &mut Context<Self>) {
        self.state
            .settings
            .update(cx, |settings, cx| settings.update(change, cx));
    }

    fn navigation(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let rows: Vec<_> = Page::ALL
            .into_iter()
            .enumerate()
            .map(|(index, page)| {
                Row::tree(("settings-page", index), 0)
                    .accessible_label(page.title())
                    .selected(page == self.page)
                    .child(subheading(page.title()))
                    .on_click(cx.listener(move |dialog, _, _, cx| dialog.show_page(page, cx)))
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(NAVIGATION_WIDTH))
            .pt(px(8.))
            .children(rows)
    }

    fn page(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        match self.page {
            Page::Appearance => self.appearance_page(cx).into_any_element(),
            Page::Editor => self.editor_page(cx).into_any_element(),
            Page::Requests => self.requests_page(cx).into_any_element(),
            Page::Shortcuts => self.shortcuts_page(cx).into_any_element(),
            Page::LocalData => self.local_data_page(cx).into_any_element(),
        }
    }
}

impl Render for SettingsDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.page(cx);
        let dialog = Dialog::new("settings", "Settings")
            .width(WIDTH)
            .on_close(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .h(px(HEIGHT))
                    .child(self.navigation(cx))
                    .child(div().flex_none().w(STROKE).bg(cx.colors().border))
                    .child(
                        div().flex_1().min_w_0().h_full().child(
                            scroll::vertical("settings-page-body")
                                .size_full()
                                .child(div().flex().flex_col().w_full().child(page)),
                        ),
                    ),
            );
        div()
            .child(dialog)
            .children(self.forget.as_ref().map(|(dialog, _)| dialog.clone()))
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/settings/mod.rs"]
mod tests;
