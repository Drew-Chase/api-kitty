use std::time::Instant;

use gpui_kit::{App, Context, IntoElement, ParentElement, Styled, Window, div, px};
use kitten_ui::prelude::*;

use super::ResponsePanel;
use super::wording::{self, Remedy};
use crate::commands::OpenSettings;
use crate::response::SendFailure;
use crate::state::View;

const LONGEST_PATH: usize = 80;

impl ResponsePanel {
    pub(super) fn render_no_operation(&self) -> impl IntoElement {
        EmptyState::new(Mascot::Idle, "No endpoint open").message("Choose an endpoint to see its response here.")
    }

    pub(super) fn render_ready(&self, cx: &App) -> impl IntoElement {
        if self.is_gone(cx) {
            return EmptyState::new(Mascot::Client, "Endpoint not in the spec")
                .message("This endpoint is no longer in the spec, so there's nothing to send.");
        }
        EmptyState::new(Mascot::Idle, "Ready when you are")
            .message("Send the request to see the response here.")
            .detail(note(send_shortcut()).color(cx.colors().muted))
    }

    pub(super) fn render_sending(&self, started_at: Instant, cx: &mut Context<Self>) -> impl IntoElement {
        let elapsed = cx.background_executor().now() - started_at;
        let sent = self.key(cx).map_or_else(String::new, |key| {
            format!(
                "{} {}, {}",
                key.method,
                wording::clip(&key.path, LONGEST_PATH),
                wording::waited(elapsed)
            )
        });
        let muted = cx.colors().muted;
        EmptyState::new(Mascot::Sending, "Chasing a response")
            .detail(StepProgress::new("sending"))
            .detail(div().max_w_full().overflow_hidden().child(code(sent).color(muted)))
            .action(
                Button::new("cancel", "Cancel")
                    .icon(Icon::Close)
                    .on_click(cx.listener(|panel, _, _, cx| panel.cancel(cx))),
            )
    }

    pub(super) fn render_failure(&self, failure: &SendFailure, cx: &mut Context<Self>) -> impl IntoElement {
        let text = wording::failure_text(failure);
        let empty = EmptyState::new(text.mascot, text.title).message(text.message);
        let empty = text
            .remedies
            .iter()
            .fold(empty, |empty, remedy| empty.action(self.remedy_button(*remedy, cx)));
        div().size_full().min_h_0().pb(px(8.)).child(empty)
    }

    fn remedy_button(&self, remedy: Remedy, cx: &mut Context<Self>) -> Button {
        match remedy {
            Remedy::TryAgain => Button::new("try-again", "Try again")
                .icon(Icon::Reset)
                .on_click(cx.listener(|panel, _, _, cx| panel.send(cx))),
            Remedy::ChangeServer => Button::new("change-server", "Change server")
                .icon(Icon::Globe)
                .on_click(cx.listener(|panel, _, _, cx| panel.change_server(cx))),
            Remedy::OpenSettings => Button::new("open-settings", "Open settings")
                .icon(Icon::Gear)
                .on_click(|_, window: &mut Window, cx| window.dispatch_action(Box::new(OpenSettings), cx)),
        }
    }

    fn change_server(&mut self, cx: &mut Context<Self>) {
        let workspace = self.state.workspace.clone();
        workspace.update(cx, |workspace, cx| workspace.show_view(View::Servers, cx));
    }
}

fn send_shortcut() -> &'static str {
    if cfg!(target_os = "macos") {
        "Cmd+Enter"
    } else {
        "Ctrl+Enter"
    }
}
