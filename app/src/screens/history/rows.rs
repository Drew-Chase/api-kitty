use std::ops::Range;

use gpui_kit::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, StatefulInteractiveElement,
    Styled, Window, div, px,
};
use jiff::{Timestamp, tz::TimeZone};
use kitten_storage::{HistoryEntry, Uuid};
use kitten_ui::{pixel::FocusRing, prelude::*};

use super::{HistoryPanel, entries, entries::Outcome, format};

struct Clock {
    now: Timestamp,
    zone: TimeZone,
}

impl HistoryPanel {
    pub(super) fn rows(
        &mut self,
        visible: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(document) = &self.document else {
            return Vec::new();
        };
        let history = document.read(cx).history();
        let visible: Vec<(usize, HistoryEntry)> = visible
            .filter_map(|position| Some((position, history.get(*self.shown.get(position)?)?.clone())))
            .collect();
        let clock = Clock {
            now: Timestamp::now(),
            zone: TimeZone::system(),
        };
        let shows_focus = self.focus.contains_focused(window, cx) && window.last_input_was_keyboard();
        visible
            .into_iter()
            .map(|(position, entry)| {
                let is_cursor = self.cursor == Some(entry.id);
                let id = entry.id;
                let on_right_click = cx.listener(move |panel, _, window, cx| {
                    panel.focus.focus(window, cx);
                    panel.move_cursor(position, cx);
                });
                div()
                    .relative()
                    .w_full()
                    .on_mouse_down(MouseButton::Right, on_right_click)
                    .child(self.row(position, entry, is_cursor, &clock, cx))
                    .children(FocusRing::Inside.when(is_cursor && shows_focus, cx))
                    .children(is_cursor.then(|| send_again_button(id, cx)))
                    .into_any_element()
            })
            .collect()
    }

    fn row(
        &self,
        position: usize,
        entry: HistoryEntry,
        is_cursor: bool,
        clock: &Clock,
        cx: &mut Context<Self>,
    ) -> TableRow {
        let colors = cx.colors();
        let muted = colors.muted;
        let failed = colors.server;
        let outcome = Outcome::of(&entry);
        let status = match outcome {
            Outcome::Status(status) => StatusLabel::new(status).into_any_element(),
            Outcome::Cancelled => code(outcome.text()).color(muted).into_any_element(),
            Outcome::Failed => code(outcome.text()).bold().color(failed).into_any_element(),
        };
        let reason = entry.error.clone().filter(|_| outcome == Outcome::Failed);
        let server = entries::server_name(&entry.server, &self.servers).to_owned();
        let id = entry.id;
        TableRow::new(("sent", position), self.columns.clone())
            .selected(is_cursor)
            .cell(status)
            .cell(request_cell(position, &entry, reason, muted))
            .cell(hinted(
                ("server", position),
                code(server).truncate().color(muted),
                entry.server.clone(),
            ))
            .cell(code(format::duration(entry.elapsed_ms)).truncate())
            .cell(hinted(
                ("time", position),
                code(format::relative(entry.sent_at, clock.now, &clock.zone))
                    .truncate()
                    .color(muted),
                format::exact(entry.sent_at, &clock.zone),
            ))
            .on_click(cx.listener(move |panel, _, window, cx| {
                panel.focus.focus(window, cx);
                panel.open_entry(id, cx);
            }))
    }
}

fn request_cell(position: usize, entry: &HistoryEntry, reason: Option<String>, muted: gpui_kit::Hsla) -> AnyElement {
    let tip = match &reason {
        Some(reason) => format!("{} {}: {reason}", entry.method, entry.path),
        None => format!("{} {}", entry.method, entry.path),
    };
    let text = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .w_full()
        .min_w_0()
        .child(MethodLabel::new(&entry.method))
        .child(div().min_w_0().child(code(entry.path.clone()).truncate()))
        .children(reason.map(|reason| div().flex_1().min_w_0().child(note(reason).truncate().color(muted))));
    hinted(("request", position), text, tip).into_any_element()
}

fn hinted(id: (&'static str, usize), content: impl IntoElement, tip: String) -> impl IntoElement {
    div().id(id).w_full().min_w_0().tooltip(tooltip(tip)).child(content)
}

fn send_again_button(id: Uuid, cx: &mut Context<HistoryPanel>) -> impl IntoElement + use<> {
    let button = IconButton::new("send-again", Icon::Send, "Send again")
        .on_click(cx.listener(move |panel, _, _, cx| panel.send_again(id, cx)));
    div()
        .absolute()
        .right(px(8.))
        .top_0()
        .bottom_0()
        .flex()
        .items_center()
        .child(button)
}
