pub(super) mod path;
mod recent;
mod when;

use std::path::PathBuf;

use gpui_kit::{
    Context, ExternalPaths, InteractiveElement, IntoElement, ParentElement, Render, Styled, Subscription, Window, div,
    prelude::FluentBuilder, px,
};
use jiff::{Timestamp, tz::TimeZone};
use kitten_ui::layout::{card, column, line};
use kitten_ui::prelude::*;
use kitten_ui::progress::StepProgress;
use kitten_ui::scroll;

use crate::commands::{ImportCollections, NewSpec};
use crate::state::{AppState, RecentSpec, WorkspaceEvent};
use recent::recent_item;
use when::describe_age;

const COLUMN_GAP: f32 = 88.;
const ACTIONS_WIDTH: f32 = 520.;
const DROP_HEIGHT: f32 = 62.;
const EMPTY_RECENT_HEIGHT: f32 = 66.;
const RECENT_LIST_HEIGHT: f32 = 264.;

struct Clock {
    now: Timestamp,
    zone: TimeZone,
}

pub struct Welcome {
    state: AppState,
    _subscriptions: Vec<Subscription>,
}

impl Welcome {
    pub fn new(state: AppState, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&state.workspace, |_, _, event: &WorkspaceEvent, cx| {
            if matches!(event, WorkspaceEvent::RecentChanged | WorkspaceEvent::OpeningChanged) {
                cx.notify();
            }
        });
        Self {
            state,
            _subscriptions: vec![subscription],
        }
    }

    fn open_paths(&self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        self.state.workspace.update(cx, |workspace, cx| {
            for path in paths {
                workspace.open(path, cx);
            }
        });
    }
}

impl Render for Welcome {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let opening = self.state.workspace.read(cx).is_opening();
        let recent: Vec<RecentSpec> = self.state.workspace.read(cx).recent().to_vec();
        let clock = Clock {
            now: Timestamp::now(),
            zone: TimeZone::system(),
        };
        let rows = self.recent_rows(&recent, &clock, window, cx);
        let actions = self.actions(opening, rows, cx);
        div()
            .id("welcome")
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(COLUMN_GAP))
            .on_drop(cx.listener(|view, paths: &ExternalPaths, _, cx| view.open_paths(paths.0.to_vec(), cx)))
            .child(self.identity(cx))
            .child(actions)
    }
}

impl Welcome {
    fn identity(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colors = cx.colors();
        column()
            .items_center()
            .gap(px(18.))
            .child(mascot(Mascot::Idle).scale(14))
            .child(display("API Kitten"))
            .child(note("Build and test APIs from OpenAPI files").color(colors.muted))
    }

    fn actions(
        &self,
        opening: bool,
        rows: Vec<gpui_kit::AnyElement>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = cx.colors();
        let workspace = self.state.workspace.clone();
        let open_picker = {
            let workspace = workspace.clone();
            move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut gpui_kit::App| {
                workspace.update(cx, |workspace, cx| workspace.choose_and_open(cx));
            }
        };
        let open_sample = {
            let workspace = workspace.clone();
            move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut gpui_kit::App| {
                workspace.update(cx, |workspace, cx| workspace.open_sample(cx));
            }
        };
        let buttons = line()
            .gap(px(10.))
            .child(
                Button::new("open-spec", "Open a spec")
                    .primary()
                    .icon(Icon::Folder)
                    .disabled(opening)
                    .on_click(open_picker),
            )
            .child(
                Button::new("create-spec", "Create a spec")
                    .icon(Icon::Plus)
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(NewSpec), cx)),
            )
            .child(
                Button::new("open-sample", "Open sample")
                    .icon(Icon::Paw)
                    .disabled(opening)
                    .on_click(open_sample),
            );
        column()
            .w(px(ACTIONS_WIDTH))
            .gap(px(16.))
            .child(buttons)
            .when(opening, |column| {
                column.child(
                    line()
                        .gap(px(10.))
                        .child(StepProgress::new("opening"))
                        .child(note("Opening the spec").color(colors.muted)),
                )
            })
            .child(subheading("Recent files"))
            .child(recent_card(rows, cx))
            .child(drop_zone(cx))
            .child(import_line(cx))
    }

    fn recent_rows(
        &self,
        recent: &[RecentSpec],
        clock: &Clock,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<gpui_kit::AnyElement> {
        let mut rows = Vec::with_capacity(recent.len());
        for (index, spec) in recent.iter().enumerate() {
            let open_path = spec.path.clone();
            let forget_path = spec.path.clone();
            let open_state = self.state.workspace.clone();
            let forget_state = self.state.workspace.clone();
            let age = describe_age(spec.opened_at, clock.now, &clock.zone);
            let element = recent_item(
                index,
                spec,
                age,
                move |_, cx| open_state.update(cx, |workspace, cx| workspace.open(open_path.clone(), cx)),
                move |_, cx| forget_state.update(cx, |workspace, cx| workspace.forget_recent(&forget_path, cx)),
                window,
                cx,
            );
            rows.push(gpui_kit::IntoElement::into_any_element(element));
        }
        rows
    }
}

fn recent_card(rows: Vec<gpui_kit::AnyElement>, cx: &mut Context<Welcome>) -> impl IntoElement + use<> {
    let colors = cx.colors();
    let content = if rows.is_empty() {
        div()
            .flex()
            .items_center()
            .justify_center()
            .h(px(EMPTY_RECENT_HEIGHT))
            .child(note("No recent files yet").color(colors.muted))
            .into_any_element()
    } else {
        scroll::vertical("recent-list")
            .max_h(px(RECENT_LIST_HEIGHT))
            .child(column().children(rows))
            .into_any_element()
    };
    card(cx).child(content)
}

fn drop_zone(cx: &mut Context<Welcome>) -> impl IntoElement + use<> {
    let colors = cx.colors();
    card(cx)
        .h(px(DROP_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .child(note("Drop an OpenAPI v3 file here, JSON or YAML").color(colors.muted))
}

fn import_line(cx: &mut Context<Welcome>) -> impl IntoElement + use<> {
    let import = Button::new("import", "Import")
        .icon(Icon::Inbox)
        .on_click(|_, window, cx| window.dispatch_action(Box::new(ImportCollections), cx));
    line()
        .gap(px(12.))
        .child(note("Coming from Bruno, Postman or Insomnia?").color(cx.colors().muted))
        .child(spacer())
        .child(import)
}
