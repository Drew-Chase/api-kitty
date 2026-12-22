use gpui_kit::{Context, IntoElement, ParentElement, Styled, Window, div, prelude::FluentBuilder, px};
use kitten_ui::prelude::*;

use super::SettingsDialog;
use super::row::setting_row;

const LONGEST_TIMEOUT: u64 = 86_400;
const TLS_WARNING: &str = "Certificates are not checked. Someone on your network could read or change what you \
                           send and receive, secrets included. Turn this on again when you are done testing.";

pub fn parse_timeout(text: &str) -> Option<u64> {
    let seconds = text.trim().parse().ok()?;
    (1..=LONGEST_TIMEOUT).contains(&seconds).then_some(seconds)
}

impl SettingsDialog {
    pub(super) fn keep_timeout(&mut self, cx: &mut Context<Self>) {
        let typed = parse_timeout(&self.timeout.read(cx).value());
        self.timeout_error = typed.is_none();
        if let Some(seconds) = typed {
            self.change(move |settings| settings.request_timeout_seconds = seconds, cx);
        }
        cx.notify();
    }

    pub(super) fn show_timeout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let seconds = self.state.settings.read(cx).current().request_timeout_seconds.max(1);
        self.timeout_error = false;
        self.timeout
            .update(cx, |timeout, cx| timeout.set_value(seconds.to_string(), window, cx));
        cx.notify();
    }

    pub(super) fn requests_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let settings = self.state.settings.read(cx).current().clone();
        let timeout = div().w(px(150.)).child(
            TextField::new(&self.timeout)
                .accessible_label("Request timeout in seconds")
                .invalid(self.timeout_error)
                .suffix(note("seconds").color(cx.colors().muted)),
        );
        let description = if self.timeout_error {
            "Type a whole number of seconds from 1 to 86400."
        } else {
            "How long to wait for an answer"
        };
        let redirects = Switch::new("follow-redirects", settings.follow_redirects)
            .accessible_label("Follow redirects")
            .on_change(cx.listener(|dialog, on: &bool, _, cx| {
                let on = *on;
                dialog.change(move |settings| settings.follow_redirects = on, cx);
            }));
        let tls = Switch::new("verify-tls", settings.verify_tls)
            .accessible_label("Verify TLS certificates")
            .on_change(cx.listener(|dialog, on: &bool, _, cx| {
                let on = *on;
                dialog.change(move |settings| settings.verify_tls = on, cx);
            }));
        div()
            .flex()
            .flex_col()
            .child(setting_row("Request timeout", description, timeout, cx))
            .child(setting_row(
                "Follow redirects",
                "Go where a 3xx answer points",
                redirects,
                cx,
            ))
            .child(setting_row(
                "Verify TLS certificates",
                "Check who you are talking to over HTTPS",
                tls,
                cx,
            ))
            .when(!settings.verify_tls, |page| {
                page.child(div().p(px(12.)).child(Notice::new(Icon::Warn, TLS_WARNING)))
            })
    }
}
