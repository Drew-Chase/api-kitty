use gpui_kit::{Action, App, Context, Div, Entity, InteractiveElement, WeakEntity, Window};

use super::Shell;
use super::overlay::OverlayKind;
use super::workbench::PanelKind;
use crate::commands::{
    CancelRequest, CloseSpec, ImportCollections, InstallUpdate, NameSpec, NewEndpoint, NewSpec, OpenPalette,
    OpenSettings, OpenSpec, Quit, Redo, ResetLayout, SaveSpec, SaveSpecAs, SendRequest, ShowReleases, ToggleDocs,
    ToggleEndpoints, ToggleHistory, ToggleProblems, ToggleResponse, Undo,
};
use crate::state::{OpenDocument, Updates, Workspace};

type DocumentCommand = fn(&mut Workspace, &Entity<OpenDocument>, &mut Context<Workspace>);

pub fn quit(shell: &WeakEntity<Shell>, window: &mut Window, cx: &mut App) {
    after_typing(shell, window, cx, |shell, cx| {
        shell.state.request_quit(cx);
    });
}

pub fn restart_to_update(shell: &WeakEntity<Shell>, window: &mut Window, cx: &mut App) {
    after_typing(shell, window, cx, |shell, cx| {
        shell.state.updates.update(cx, Updates::restart);
    });
}

fn after_typing(
    shell: &WeakEntity<Shell>,
    window: &mut Window,
    cx: &mut App,
    run: impl FnOnce(&mut Shell, &mut Context<Shell>) + 'static,
) {
    let shell = shell.clone();
    window.defer(cx, move |window, cx| {
        let focused = window.focused(cx);
        window.blur(cx);
        window.draw(cx).clear(cx);
        if let Some(focused) = focused {
            focused.focus(window, cx);
        }
        window.defer(cx, move |_, cx| {
            let _ = shell.update(cx, run);
        });
    });
}

impl Shell {
    pub(super) fn with_commands(&self, root: Div, cx: &mut Context<Self>) -> Div {
        let root = self.with_file_commands(root, cx);
        let root = self.with_panel_commands(root, cx);
        if self.accepts_commands() {
            return root;
        }
        root.on_action(ignore::<OpenSpec>)
            .on_action(ignore::<Undo>)
            .on_action(ignore::<Redo>)
            .on_action(ignore::<SendRequest>)
            .on_action(ignore::<CancelRequest>)
    }

    fn with_file_commands(&self, root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(cx.listener(|_, _: &Quit, window, cx| quit(&cx.weak_entity(), window, cx)))
            .on_action(cx.listener(|shell, _: &SaveSpec, window, cx| {
                shell.on_document(window, cx, |workspace, document, cx| {
                    workspace.save(document, cx).detach();
                });
            }))
            .on_action(cx.listener(|shell, _: &SaveSpecAs, window, cx| {
                shell.on_document(window, cx, |workspace, document, cx| {
                    workspace.save_as(document, cx).detach();
                });
            }))
            .on_action(cx.listener(|shell, _: &CloseSpec, window, cx| {
                shell.on_document(window, cx, Workspace::request_close);
            }))
            .on_action(cx.listener(|shell, _: &NewSpec, window, cx| shell.open_new_spec(window, cx)))
            .on_action(cx.listener(|shell, _: &ImportCollections, window, cx| shell.open_import(window, cx)))
            .on_action(cx.listener(|shell, _: &NameSpec, window, cx| shell.open_name_spec(window, cx)))
            .on_action(cx.listener(|shell, _: &NewEndpoint, window, cx| shell.open_new_endpoint(window, cx)))
    }

    fn with_panel_commands(&self, root: Div, cx: &mut Context<Self>) -> Div {
        let root = root
            .on_action(cx.listener(|shell, _: &OpenPalette, window, cx| shell.toggle_palette(window, cx)))
            .on_action(cx.listener(|shell, _: &OpenSettings, window, cx| shell.open_settings(window, cx)))
            .on_action(cx.listener(|shell, _: &ShowReleases, window, cx| shell.open_releases(window, cx)))
            .on_action(cx.listener(|shell, _: &InstallUpdate, _, cx| {
                shell.state.updates.update(cx, Updates::install);
            }))
            .on_action(cx.listener(|shell, _: &ResetLayout, window, cx| shell.reset_layout(window, cx)));
        let root = toggles::<ToggleEndpoints>(root, PanelKind::Explorer, cx);
        let root = toggles::<ToggleResponse>(root, PanelKind::Response, cx);
        let root = toggles::<ToggleDocs>(root, PanelKind::Docs, cx);
        let root = toggles::<ToggleHistory>(root, PanelKind::History, cx);
        toggles::<ToggleProblems>(root, PanelKind::Problems, cx)
    }

    fn on_document(&self, window: &mut Window, cx: &mut Context<Self>, run: DocumentCommand) {
        if !self.accepts_commands() {
            return;
        }
        let Some(document) = self.state.active_document(cx) else {
            return;
        };
        after_typing(&cx.weak_entity(), window, cx, move |shell, cx| {
            let workspace = shell.state.workspace.clone();
            workspace.update(cx, |workspace, cx| run(workspace, &document, cx));
        });
    }

    fn reset_layout(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.accepts_commands() || self.open_overlay() == Some(OverlayKind::Settings) {
            self.workbench
                .update(cx, |workbench, cx| workbench.reset_layout(window, cx));
        }
    }

    fn toggle(&self, panel: PanelKind, window: &mut Window, cx: &mut Context<Self>) {
        if self.accepts_commands() {
            self.workbench
                .update(cx, |workbench, cx| workbench.toggle(panel, window, cx));
        }
    }
}

fn toggles<A: Action>(root: Div, panel: PanelKind, cx: &mut Context<Shell>) -> Div {
    root.on_action(cx.listener(move |shell, _: &A, window, cx| shell.toggle(panel, window, cx)))
}

fn ignore<A: Action>(_: &A, _: &mut Window, _: &mut App) {}
