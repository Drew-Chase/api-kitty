mod commands;
mod disk_notice;
mod menus;
mod overlay;
mod rail;
mod server_choice;
mod status;
mod title_bar;
mod workbench;

use gpui_kit::{
    App, AppContext, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement, ParentElement, Render,
    Styled, Subscription, Window, div,
};
use kitten_ui::{
    frame,
    toast::{self, Toast},
};

use crate::screens::welcome::Welcome;
use crate::state::{AppSettings, AppState, Notice, NoticeKind, OpenDocument, UpdatesEvent, Workspace, WorkspaceEvent};
use crate::window_frame::{self, WindowFrame};
use crate::window_placement::WindowKeeper;
use overlay::Overlay;
use status::StatusBar;
use workbench::Workbench;

pub use workbench::NoRequestPanel;

const APP_NAME: &str = "API Kitten";

pub struct Shell {
    state: AppState,
    welcome: Entity<Welcome>,
    workbench: Entity<Workbench>,
    status: Entity<StatusBar>,
    overlay: Option<Overlay>,
    focus: FocusHandle,
    focus_to_return: Option<FocusHandle>,
    may_drag_window: bool,
    window_frame: WindowFrame,
    document_changes: Option<Subscription>,
    _window_keeper: Entity<WindowKeeper>,
    _subscriptions: Vec<Subscription>,
}

impl Shell {
    pub fn new(state: AppState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let workbench = cx.new(|cx| Workbench::new(state.clone(), window, cx));
        let subscriptions = Self::subscribe(&state, &workbench, window, cx);
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            commands::quit(&weak, window, cx);
            false
        });
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let window_frame = WindowFrame::of_new_window(state.settings.read(cx).current().system_window_frame);
        let mut shell = Self {
            welcome: cx.new(|cx| Welcome::new(state.clone(), window, cx)),
            status: cx.new(|cx| StatusBar::new(state.clone(), cx)),
            workbench,
            _window_keeper: cx.new(|cx| WindowKeeper::new(state.clone(), window, cx)),
            state,
            overlay: None,
            focus,
            focus_to_return: None,
            may_drag_window: false,
            window_frame,
            document_changes: None,
            _subscriptions: subscriptions,
        };
        shell.follow_document(window, cx);
        shell.find_supported_buttons(cx);
        shell
    }

    fn subscribe(
        state: &AppState,
        workbench: &Entity<Workbench>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Subscription> {
        let settings = state.settings.clone();
        vec![
            cx.observe_window_appearance(window, move |_, _, cx| {
                settings.update(cx, |settings, cx| settings.follow_system_appearance(cx));
            }),
            cx.subscribe_in(&state.workspace, window, Self::on_workspace_event),
            cx.subscribe_in(&state.updates, window, |_, _, event, window, cx| match event {
                UpdatesEvent::ReadyToRestart => commands::restart_to_update(&cx.weak_entity(), window, cx),
            }),
            cx.observe(&state.workspace, |_, _, cx| cx.notify()),
            cx.observe(workbench, |_, _, cx| cx.notify()),
            cx.observe_in(&state.settings, window, Self::follow_window_frame),
            cx.on_focus_lost(window, |shell, window, cx| {
                if shell.overlay.is_none() {
                    shell.return_focus(window, cx);
                }
            }),
        ]
    }

    fn follow_window_frame(&mut self, settings: Entity<AppSettings>, window: &mut Window, cx: &mut Context<Self>) {
        let uses_system = settings.read(cx).current().system_window_frame;
        if self.window_frame.change(uses_system) {
            window.request_decorations(window_frame::wanted_decorations(uses_system));
        }
        cx.notify();
    }

    fn find_supported_buttons(&self, cx: &mut Context<Self>) {
        let Some(finding) = window_frame::ask_window_manager(cx) else {
            return;
        };
        cx.spawn(async move |shell, cx| {
            if let Some(supported) = finding.await {
                let _ = shell.update(cx, |shell, cx| {
                    shell.window_frame.set_supported(supported);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn on_workspace_event(
        &mut self,
        _: &Entity<Workspace>,
        event: &WorkspaceEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            WorkspaceEvent::ActiveDocumentChanged => self.follow_document(window, cx),
            WorkspaceEvent::DocumentClosed(closed) => self.document_closed(*closed, window, cx),
            WorkspaceEvent::ConfirmClose(document) => self.ask_before_closing(document.clone(), window, cx),
            WorkspaceEvent::ConfirmQuit(unsaved) => self.ask_before_quitting(unsaved.clone(), window, cx),
            WorkspaceEvent::SaveConflict(document) => self.ask_about_conflict(document.clone(), window, cx),
            WorkspaceEvent::Notice(notice) => toast::show(toast_for(notice), cx),
            _ => {}
        }
    }

    fn follow_document(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let document = self.state.active_document(cx);
        self.document_changes = document.as_ref().map(|document| {
            cx.observe_in(document, window, |_, document, window, cx| {
                window.set_window_title(&window_title(Some(document.read(cx))));
                cx.notify();
            })
        });
        let title = window_title(document.as_ref().map(|document| document.read(cx)));
        window.set_window_title(&title);
        cx.notify();
    }
}

fn toast_for(notice: &Notice) -> Toast {
    match notice.kind {
        NoticeKind::Info => Toast::info(notice.message.clone()),
        NoticeKind::Error => Toast::error(notice.message.clone()),
    }
}

fn window_title(document: Option<&OpenDocument>) -> String {
    match document {
        Some(document) if document.is_dirty() => format!("{} (unsaved) - {APP_NAME}", document.display_name()),
        Some(document) => format!("{} - {APP_NAME}", document.display_name()),
        None => APP_NAME.to_owned(),
    }
}

impl Focusable for Shell {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let stage = if self.state.active_document(cx).is_some() {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .children(self.disk_notice(cx))
                .child(div().flex_1().min_w_0().min_h_0().child(self.workbench.clone()))
        } else {
            frame::stage().child(self.welcome.clone())
        };
        let root = frame::root(cx).track_focus(&self.focus);
        self.with_commands(root, cx)
            .child(self.title_bar(window, cx))
            .child(frame::body().child(self.rail(cx)).child(stage))
            .child(self.status.clone())
            .children(self.overlay_layer())
            .child(toast::layer(cx))
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/shell/mod.rs"]
mod tests;
